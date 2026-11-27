use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::{json, Value};

pub const FOLDER_LAYOUT_FILE: &str = ".herdr-layout.toml";

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub tabs: Vec<Tab>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Tab {
    pub label: Option<String>,
    #[serde(default)]
    pub root: Node,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Right,
    Down,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Node {
    Split {
        split: Direction,
        #[serde(default = "half")]
        ratio: f32,
        first: Box<Node>,
        second: Box<Node>,
    },
    Pane(Pane),
}

impl Default for Node {
    fn default() -> Self {
        Node::Pane(Pane::default())
    }
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Pane {
    pub label: Option<String>,
    /// Relative to the chosen folder; absolute and `~` paths are used as they are.
    pub cwd: Option<String>,
    pub command: Option<Command>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum Command {
    Argv(Vec<String>),
    Line(String),
}

fn half() -> f32 {
    0.5
}

impl Layout {
    pub fn parse(text: &str) -> Result<Self, String> {
        let layout: Layout = toml::from_str(text).map_err(|e| e.to_string())?;
        layout.validate()?;
        Ok(layout)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.tabs.is_empty() {
            return Err("a layout needs at least one [[tabs]] entry".to_string());
        }
        self.tabs.iter().try_for_each(|tab| tab.root.validate())
    }

    /// `Ok(None)` when the folder has no layout file.
    pub fn from_folder(dir: &Path) -> Result<Option<Self>, String> {
        let path = dir.join(FOLDER_LAYOUT_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text)
                .map(Some)
                .map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }
}

impl Node {
    fn validate(&self) -> Result<(), String> {
        match self {
            Node::Split {
                ratio,
                first,
                second,
                ..
            } => {
                if !(*ratio > 0.0 && *ratio < 1.0) {
                    return Err(format!("split ratio {ratio} must be between 0 and 1"));
                }
                first.validate()?;
                second.validate()
            }
            Node::Pane(pane) => match &pane.command {
                Some(Command::Argv(argv)) if argv.is_empty() => {
                    Err("a pane command cannot be an empty list".to_string())
                }
                _ => Ok(()),
            },
        }
    }

    /// The `LayoutNode` tree that herdr's `layout.apply` takes, rooted at `dir`.
    pub fn to_api(&self, dir: &Path) -> Value {
        match self {
            Node::Split {
                split,
                ratio,
                first,
                second,
            } => json!({
                "type": "split",
                "direction": match split {
                    Direction::Right => "right",
                    Direction::Down => "down",
                },
                "ratio": ratio,
                "first": first.to_api(dir),
                "second": second.to_api(dir),
            }),
            Node::Pane(pane) => {
                let cwd = match &pane.cwd {
                    Some(cwd) => dir.join(crate::paths::expand(cwd)),
                    None => dir.to_path_buf(),
                };
                let mut node = json!({
                    "type": "pane",
                    "cwd": cwd.display().to_string(),
                });
                if let Some(label) = &pane.label {
                    node["label"] = json!(label);
                }
                if let Some(command) = &pane.command {
                    node["command"] = json!(command.argv());
                }
                if !pane.env.is_empty() {
                    node["env"] = json!(pane.env);
                }
                node
            }
        }
    }
}

impl Command {
    fn argv(&self) -> Vec<String> {
        match self {
            Command::Argv(argv) => argv.clone(),
            Command::Line(line) => vec!["sh".into(), "-c".into(), line.clone()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEV: &str = r#"
        [[tabs]]
        label = "code"
        [tabs.root]
        split = "right"
        ratio = 0.6
        first = { command = ["nvim", "."] }
        second = { label = "agent", command = "claude", cwd = "sub", env = { A = "1" } }

        [[tabs]]
        label = "shell"
    "#;

    #[test]
    fn parses_tabs_and_splits() {
        let layout = Layout::parse(DEV).unwrap();
        assert_eq!(layout.tabs.len(), 2);
        assert_eq!(layout.tabs[1].root, Node::default());
    }

    #[test]
    fn converts_to_api_tree_rooted_at_folder() {
        let layout = Layout::parse(DEV).unwrap();
        let tree = layout.tabs[0].root.to_api(Path::new("/w/proj"));
        assert_eq!(
            tree,
            json!({
                "type": "split",
                "direction": "right",
                "ratio": 0.6f32,
                "first": {"type": "pane", "cwd": "/w/proj", "command": ["nvim", "."]},
                "second": {
                    "type": "pane",
                    "cwd": "/w/proj/sub",
                    "label": "agent",
                    "command": ["sh", "-c", "claude"],
                    "env": {"A": "1"},
                },
            })
        );
    }

    #[test]
    fn absolute_pane_cwd_is_kept() {
        let node = Node::Pane(Pane {
            cwd: Some("/tmp".into()),
            ..Pane::default()
        });
        assert_eq!(node.to_api(Path::new("/w"))["cwd"], json!("/tmp"));
    }

    #[test]
    fn rejects_empty_layout() {
        assert!(Layout::parse("tabs = []").is_err());
    }

    #[test]
    fn rejects_bad_ratio() {
        let text = r#"
            [[tabs]]
            root = { split = "down", ratio = 1.5, first = {}, second = {} }
        "#;
        assert!(Layout::parse(text).unwrap_err().contains("ratio"));
    }

    #[test]
    fn rejects_empty_argv() {
        let text = r#"
            [[tabs]]
            root = { command = [] }
        "#;
        assert!(Layout::parse(text).is_err());
    }

    #[test]
    fn folder_without_file_has_no_layout() {
        let dir = std::env::temp_dir().join("herdr-sessionizer-test-no-folder-layout");
        assert_eq!(Layout::from_folder(&dir).unwrap(), None);
    }
}

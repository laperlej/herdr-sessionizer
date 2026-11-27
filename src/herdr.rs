use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::{json, Value};

use crate::layout::Layout;

pub struct Client {
    socket: PathBuf,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Workspace {
    pub workspace_id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub focused: bool,
    #[serde(default)]
    pub agent_status: AgentStatus,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    Idle,
    Working,
    Blocked,
    Done,
    #[default]
    #[serde(other)]
    Unknown,
}

impl Client {
    /// The socket of the session that launched the plugin; herdr sets it for every
    /// plugin command.
    pub fn from_env() -> Result<Self, String> {
        std::env::var_os("HERDR_SOCKET_PATH")
            .map(|socket| Self {
                socket: socket.into(),
            })
            .ok_or_else(|| "HERDR_SOCKET_PATH is not set: run this from herdr".to_string())
    }

    fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let line = json!({"id": method, "method": method, "params": params}).to_string() + "\n";
        let reply = transport::round_trip(&self.socket, line.as_bytes())
            .map_err(|e| format!("{}: {e}", self.socket.display()))?;
        let reply: Value =
            serde_json::from_str(&reply).map_err(|e| format!("bad reply to {method}: {e}"))?;
        if let Some(error) = reply.get("error") {
            let message = error["message"].as_str().unwrap_or("unknown error");
            return Err(format!("{method}: {message}"));
        }
        Ok(reply["result"].clone())
    }

    pub fn workspaces(&self) -> Result<Vec<Workspace>, String> {
        let result = self.request("workspace.list", json!({}))?;
        serde_json::from_value(result["workspaces"].clone()).map_err(|e| e.to_string())
    }

    pub fn focus_workspace(&self, workspace_id: &str) -> Result<(), String> {
        self.request("workspace.focus", json!({"workspace_id": workspace_id}))
            .map(drop)
    }

    /// Focuses the workspace named after `dir`, or creates it there with `layout`.
    pub fn open_folder(
        &self,
        dir: &Path,
        name: &str,
        layout: Option<&Layout>,
    ) -> Result<(), String> {
        if let Some(existing) = self.workspaces()?.into_iter().find(|w| w.label == name) {
            return self.focus_workspace(&existing.workspace_id);
        }
        let created = self.request(
            "workspace.create",
            json!({
                "cwd": dir.display().to_string(),
                "label": name,
                "focus": layout.is_none(),
            }),
        )?;
        let Some(layout) = layout else {
            return Ok(());
        };
        let workspace_id = id(&created["workspace"]["workspace_id"])?;
        let first_tab = id(&created["tab"]["tab_id"])?;
        // A replaced tab moves to the end of the tab list, so the first tab has to be
        // replaced before any other is added or it would end up last.
        for (index, tab) in layout.tabs.iter().enumerate() {
            let mut params = json!({
                "root": tab.root.to_api(dir),
                "tab_label": tab.label,
                "focus": index == 0,
            });
            if index == 0 {
                params["tab_id"] = json!(first_tab);
            } else {
                params["workspace_id"] = json!(workspace_id);
            }
            self.request("layout.apply", params)?;
        }
        self.focus_workspace(&workspace_id)
    }

    pub fn open_popup(&self, plugin_id: &str, entrypoint: &str) -> Result<(), String> {
        self.request(
            "plugin.pane.open",
            json!({"plugin_id": plugin_id, "entrypoint": entrypoint}),
        )
        .map(drop)
    }
}

fn id(value: &Value) -> Result<String, String> {
    value
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| "herdr reply is missing an id".to_string())
}

#[cfg(unix)]
mod transport {
    use super::*;
    use std::os::unix::net::UnixStream;

    pub fn round_trip(socket: &Path, request: &[u8]) -> std::io::Result<String> {
        let mut stream = UnixStream::connect(socket)?;
        stream.write_all(request)?;
        let mut reply = String::new();
        BufReader::new(stream).read_line(&mut reply)?;
        Ok(reply)
    }
}

#[cfg(windows)]
mod transport {
    use super::*;

    pub fn round_trip(socket: &Path, request: &[u8]) -> std::io::Result<String> {
        let mut pipe = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(socket)?;
        pipe.write_all(request)?;
        let mut reply = String::new();
        BufReader::new(pipe).read_line(&mut reply)?;
        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_workspace_list_with_unknown_status() {
        let workspaces: Vec<Workspace> = serde_json::from_value(json!([
            {"workspace_id": "w1", "label": "a", "focused": true, "agent_status": "working"},
            {"workspace_id": "w2", "label": "b", "agent_status": "something_new"},
            {"workspace_id": "w3"},
        ]))
        .unwrap();
        assert_eq!(workspaces[0].agent_status, AgentStatus::Working);
        assert!(workspaces[0].focused);
        assert_eq!(workspaces[1].agent_status, AgentStatus::Unknown);
        assert_eq!(workspaces[2].label, "");
    }

    /// Runs against a throwaway herdr server: `HERDR_TEST_SOCKET=<sock> cargo test -- --ignored`.
    /// Never point it at the session you work in; it creates and closes workspaces.
    #[test]
    #[ignore]
    fn opens_folder_with_layout_then_focuses_it_again() {
        let socket = std::env::var("HERDR_TEST_SOCKET").expect("HERDR_TEST_SOCKET");
        let client = Client {
            socket: socket.into(),
        };
        let dir = std::env::temp_dir().join("herdr-sessionizer-it");
        std::fs::create_dir_all(&dir).unwrap();
        let name = format!("it-{}", std::process::id());
        let layout = Layout::parse(
            r#"
            [[tabs]]
            label = "code"
            root = { split = "down", first = { label = "top" }, second = {} }
            [[tabs]]
            label = "shell"
            "#,
        )
        .unwrap();

        client.open_folder(&dir, &name, Some(&layout)).unwrap();
        let created = client.workspaces().unwrap();
        let workspace = created.iter().find(|w| w.label == name).unwrap().clone();
        assert!(workspace.focused);
        let tabs = client
            .request("tab.list", json!({"workspace_id": workspace.workspace_id}))
            .unwrap();
        let labels: Vec<&str> = tabs["tabs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["label"].as_str().unwrap())
            .collect();
        assert_eq!(labels, ["code", "shell"]);

        client.open_folder(&dir, &name, Some(&layout)).unwrap();
        let again = client.workspaces().unwrap();
        assert_eq!(again.iter().filter(|w| w.label == name).count(), 1);

        client
            .request(
                "workspace.close",
                json!({"workspace_id": workspace.workspace_id}),
            )
            .unwrap();
    }
}

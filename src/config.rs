use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::layout::Layout;
use crate::paths;

pub const CONFIG_FILE: &str = "config.toml";

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub root_dirs: Vec<String>,
    pub individual_dirs: Vec<String>,
    /// Name of the entry in `layouts` used for every new workspace.
    pub layout: Option<String>,
    pub layouts: BTreeMap<String, Layout>,
    /// Lets a `.herdr-layout.toml` inside the chosen folder pick its own layout.
    /// Off by default because that file's commands run as soon as the folder is opened.
    pub folder_layouts: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            root_dirs: vec!["~".to_string()],
            individual_dirs: Vec::new(),
            layout: None,
            layouts: BTreeMap::new(),
            folder_layouts: false,
        }
    }
}

impl Config {
    pub fn parse(text: &str) -> Result<Self, String> {
        let config: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        for (name, layout) in &config.layouts {
            layout
                .validate()
                .map_err(|e| format!("layout \"{name}\": {e}"))?;
        }
        if let Some(name) = &config.layout {
            if !config.layouts.contains_key(name) {
                return Err(format!("layout \"{name}\" is not defined under [layouts]"));
            }
        }
        Ok(config)
    }

    /// Reads `config.toml` from the plugin config directory. A missing file means defaults.
    pub fn load(dir: Option<&Path>) -> Result<Self, String> {
        let Some(dir) = dir else {
            return Ok(Self::default());
        };
        let path = dir.join(CONFIG_FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => Self::parse(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn root_dirs(&self) -> Vec<PathBuf> {
        self.root_dirs.iter().map(|d| paths::expand(d)).collect()
    }

    pub fn individual_dirs(&self) -> Vec<PathBuf> {
        self.individual_dirs
            .iter()
            .map(|d| paths::expand(d))
            .collect()
    }

    pub fn default_layout(&self) -> Option<&Layout> {
        self.layout.as_ref().and_then(|name| self.layouts.get(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_file_gives_defaults() {
        let config = Config::parse("").unwrap();
        assert_eq!(config.root_dirs, vec!["~"]);
        assert!(config.default_layout().is_none());
        assert!(!config.folder_layouts);
    }

    #[test]
    fn parses_dirs_and_named_layout() {
        let config = Config::parse(
            r#"
            root_dirs = ["~/workplace", "/srv"]
            individual_dirs = ["~/.dotfiles"]
            layout = "dev"

            [[layouts.dev.tabs]]
            label = "code"
            "#,
        )
        .unwrap();
        assert_eq!(config.root_dirs, vec!["~/workplace", "/srv"]);
        assert_eq!(config.individual_dirs, vec!["~/.dotfiles"]);
        assert_eq!(config.default_layout().unwrap().tabs.len(), 1);
    }

    #[test]
    fn rejects_unknown_layout_name() {
        let err = Config::parse(r#"layout = "missing""#).unwrap_err();
        assert!(err.contains("missing"), "{err}");
    }

    #[test]
    fn rejects_unknown_keys() {
        assert!(Config::parse(r#"root_dir = ["~"]"#).is_err());
    }

    #[test]
    fn missing_file_gives_defaults() {
        let dir = std::env::temp_dir().join("herdr-sessionizer-test-missing-config");
        let config = Config::load(Some(&dir)).unwrap();
        assert_eq!(config.root_dirs, vec!["~"]);
    }
}

use std::path::{Path, PathBuf};

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}

pub fn expand(path: &str) -> PathBuf {
    expand_with(path, home().as_deref())
}

pub fn contract(path: &Path) -> String {
    contract_with(path, home().as_deref())
}

fn expand_with(path: &str, home: Option<&Path>) -> PathBuf {
    match (path.strip_prefix('~'), home) {
        (Some(""), Some(home)) => home.to_path_buf(),
        (Some(rest), Some(home)) if rest.starts_with('/') || rest.starts_with('\\') => {
            home.join(&rest[1..])
        }
        _ => PathBuf::from(path),
    }
}

fn contract_with(path: &Path, home: Option<&Path>) -> String {
    if let Some(home) = home {
        if let Ok(rest) = path.strip_prefix(home) {
            return if rest.as_os_str().is_empty() {
                "~".to_string()
            } else {
                format!("~/{}", rest.display())
            };
        }
    }
    path.display().to_string()
}

/// A workspace is named after its folder, as a zellij session is.
pub fn workspace_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/home/me";

    #[test]
    fn expands_tilde() {
        let home = Some(Path::new(HOME));
        assert_eq!(expand_with("~", home), PathBuf::from(HOME));
        assert_eq!(expand_with("~/src", home), PathBuf::from("/home/me/src"));
        assert_eq!(expand_with("~other/src", home), PathBuf::from("~other/src"));
        assert_eq!(expand_with("/abs", home), PathBuf::from("/abs"));
        assert_eq!(expand_with("~/src", None), PathBuf::from("~/src"));
    }

    #[test]
    fn contracts_home() {
        let home = Some(Path::new(HOME));
        assert_eq!(contract_with(Path::new(HOME), home), "~");
        assert_eq!(contract_with(Path::new("/home/me/src/x"), home), "~/src/x");
        assert_eq!(contract_with(Path::new("/home/meta"), home), "/home/meta");
        assert_eq!(contract_with(Path::new("/srv"), None), "/srv");
    }

    #[test]
    fn names_workspace_after_folder() {
        assert_eq!(workspace_name(Path::new("/home/me/src/herdr")), "herdr");
        assert_eq!(workspace_name(Path::new("/")), "/");
    }
}

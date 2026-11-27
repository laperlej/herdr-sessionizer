use std::path::{Path, PathBuf};

/// Hidden folders are skipped, except this one: dotfiles repos often live there.
const SHOWN_HIDDEN: [&str; 1] = [".config"];

/// Subfolders one level below each root, plus the individual folders as they are.
pub fn candidate_dirs(roots: &[PathBuf], individual: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = roots.iter().flat_map(|root| subdirs(root)).collect();
    dirs.extend(individual.iter().filter(|d| d.is_dir()).cloned());
    dirs
}

fn subdirs(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && !is_hidden(path))
        .collect()
}

fn is_hidden(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with('.') && !SHOWN_HIDDEN.contains(&name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("herdr-sessionizer-scan-{name}"));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["a/nested", "b", ".hidden", ".config"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::write(root.join("file.txt"), "").unwrap();
        root
    }

    fn names(dirs: &[PathBuf]) -> Vec<String> {
        let mut names: Vec<String> = dirs
            .iter()
            .map(|d| d.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn lists_one_level_without_hidden_or_files() {
        let root = tree("one-level");
        assert_eq!(
            names(&candidate_dirs(&[root], &[])),
            vec![".config", "a", "b"]
        );
    }

    #[test]
    fn adds_existing_individual_dirs_only() {
        let root = tree("individual");
        let dirs = candidate_dirs(&[], &[root.join("a/nested"), root.join("missing")]);
        assert_eq!(names(&dirs), vec!["nested"]);
    }

    #[test]
    fn missing_root_is_skipped() {
        let dirs = candidate_dirs(&[PathBuf::from("/nonexistent/herdr-sessionizer")], &[]);
        assert!(dirs.is_empty());
    }
}

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use anyhow::Result;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use notify_debouncer_mini::notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer};

const DEBOUNCE: Duration = Duration::from_millis(250);

pub type Watcher = Debouncer<RecommendedWatcher>;

pub fn watch(root: PathBuf, on_change: impl Fn() + Send + 'static) -> Result<Watcher> {
    let watched_root = root.clone();
    let mut debouncer = new_debouncer(DEBOUNCE, move |result: DebounceEventResult| {
        let should_rescan = match result {
            Ok(DebouncedEventBatch::Events(events)) => {
                let gitignore = root_gitignore(&watched_root);
                events
                    .iter()
                    .any(|event| is_relevant(&event.path, &watched_root, &gitignore))
            }
            Ok(DebouncedEventBatch::Rescan) => true,
            _ => false,
        };
        if should_rescan {
            on_change();
        }
    })?;
    debouncer.watcher().watch(&root, RecursiveMode::Recursive)?;
    Ok(debouncer)
}

fn root_gitignore(root: &Path) -> Gitignore {
    let mut builder = GitignoreBuilder::new(root);
    builder.add(root.join(".gitignore"));
    builder.build().unwrap_or_else(|_| Gitignore::empty())
}

fn is_relevant(path: &Path, root: &Path, gitignore: &Gitignore) -> bool {
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    if relative
        .components()
        .any(|part| part == Component::Normal(".git".as_ref()))
    {
        return false;
    }
    let is_dir = path.is_dir();
    !gitignore.matched_path_or_any_parents(path, is_dir).is_ignore()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gitignore(root: &Path, patterns: &[&str]) -> Gitignore {
        let mut builder = GitignoreBuilder::new(root);
        for pattern in patterns {
            builder.add_line(None, pattern).unwrap();
        }
        builder.build().unwrap()
    }

    #[test]
    fn ignores_git_internals_and_gitignored_paths() {
        let root = Path::new("/repo");
        let rules = gitignore(root, &["target/", "*.log"]);

        assert!(!is_relevant(Path::new("/repo/.git/index"), root, &rules));
        assert!(!is_relevant(Path::new("/repo/target/debug/build.rs"), root, &rules));
        assert!(!is_relevant(Path::new("/repo/server.log"), root, &rules));
        assert!(!is_relevant(Path::new("/elsewhere/main.rs"), root, &rules));
    }

    #[test]
    fn source_changes_are_relevant() {
        let root = Path::new("/repo");
        let rules = gitignore(root, &["target/"]);

        assert!(is_relevant(Path::new("/repo/src/main.rs"), root, &rules));
        assert!(is_relevant(Path::new("/repo/.gitignore"), root, &rules));
    }
}

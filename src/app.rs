use std::cmp::Ordering;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::Instant;

use ratatui::widgets::{ListState, TableState};

use crate::counter::LineCounts;
use crate::scan::{FileStat, LanguageStat, Snapshot};

const MAX_CHANGES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortKey {
    Code,
    Comment,
    Blank,
    Files,
    Name,
}

impl SortKey {
    pub fn next(self) -> Self {
        match self {
            Self::Code => Self::Comment,
            Self::Comment => Self::Blank,
            Self::Blank => Self::Files,
            Self::Files => Self::Name,
            Self::Name => Self::Code,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Code => "code",
            Self::Comment => "comment",
            Self::Blank => "blank",
            Self::Files => "files",
            Self::Name => "name",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Languages,
    Files { language: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Table,
    Activity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Modified,
    Removed,
}

#[derive(Debug, Clone)]
pub struct Change {
    pub at: Instant,
    pub path: PathBuf,
    pub language: &'static str,
    pub kind: ChangeKind,
    pub code_delta: i64,
}

pub struct App {
    pub root: PathBuf,
    pub snapshot: Option<Snapshot>,
    pub sort: SortKey,
    pub ascending: bool,
    pub view: View,
    pub table: TableState,
    pub focus: Focus,
    pub activity: ListState,
    pub scanning: bool,
    pub watching: bool,
    pub updated_at: Option<Instant>,
    pub changes: VecDeque<Change>,
    baseline: HashMap<&'static str, u64>,
    baseline_total: u64,
    languages_view_selection: usize,
}

impl App {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            snapshot: None,
            sort: SortKey::Code,
            ascending: false,
            view: View::Languages,
            table: TableState::default().with_selected(Some(0)),
            focus: Focus::Table,
            activity: ListState::default(),
            scanning: true,
            watching: false,
            updated_at: None,
            changes: VecDeque::new(),
            baseline: HashMap::new(),
            baseline_total: 0,
            languages_view_selection: 0,
        }
    }

    pub fn apply_snapshot(&mut self, snapshot: Snapshot, now: Instant) {
        match self.snapshot.take() {
            Some(previous) => self.record_changes(previous.files, &snapshot.files, now),
            None => self.set_baseline(&snapshot),
        }
        self.snapshot = Some(snapshot);
        self.scanning = false;
        self.updated_at = Some(now);
        self.clamp_selection();
    }

    pub fn reset_session(&mut self) {
        self.changes.clear();
        self.activity.select(None);
        if let Some(snapshot) = self.snapshot.take() {
            self.set_baseline(&snapshot);
            self.snapshot = Some(snapshot);
        }
    }

    fn set_baseline(&mut self, snapshot: &Snapshot) {
        self.baseline = snapshot
            .languages
            .iter()
            .map(|stat| (stat.language.name, stat.counts.code))
            .collect();
        self.baseline_total = snapshot.total.code;
    }

    fn record_changes(&mut self, previous: Vec<FileStat>, current: &[FileStat], now: Instant) {
        let mut before: HashMap<PathBuf, FileStat> = previous.into_iter().map(|f| (f.path.clone(), f)).collect();
        let mut new_changes = Vec::new();
        for file in current {
            let (kind, old_code) = match before.remove(&file.path) {
                None => (ChangeKind::Added, 0),
                Some(old) if old.counts != file.counts => (ChangeKind::Modified, old.counts.code),
                Some(_) => continue,
            };
            new_changes.push(self.change(file, kind, file.counts.code as i64 - old_code as i64, now));
        }
        for file in before.into_values() {
            new_changes.push(self.change(&file, ChangeKind::Removed, -(file.counts.code as i64), now));
        }
        new_changes.sort_by(|a, b| a.path.cmp(&b.path));
        let inserted = new_changes.len();
        for change in new_changes.into_iter().rev() {
            self.changes.push_front(change);
        }
        self.changes.truncate(MAX_CHANGES);
        self.shift_activity_selection(inserted);
    }

    fn change(&self, file: &FileStat, kind: ChangeKind, code_delta: i64, at: Instant) -> Change {
        Change {
            at,
            path: self.relative(&file.path).to_path_buf(),
            language: file.language.name,
            kind,
            code_delta,
        }
    }

    pub fn relative<'p>(&self, path: &'p Path) -> &'p Path {
        path.strip_prefix(&self.root).unwrap_or(path)
    }

    pub fn session_delta(&self, language: &str, code: u64) -> i64 {
        code as i64 - self.baseline.get(language).copied().unwrap_or(0) as i64
    }

    pub fn total_session_delta(&self) -> i64 {
        let code = self.snapshot.as_ref().map_or(0, |s| s.total.code);
        code as i64 - self.baseline_total as i64
    }

    pub fn languages(&self) -> Vec<&LanguageStat> {
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        let mut rows: Vec<&LanguageStat> = snapshot.languages.iter().collect();
        rows.sort_by(|a, b| {
            let primary = match self.sort {
                SortKey::Name => a.language.name.cmp(b.language.name),
                SortKey::Files => a.files.cmp(&b.files),
                key => counts_key(&a.counts, key).cmp(&counts_key(&b.counts, key)),
            };
            self.directed(primary).then(a.language.name.cmp(b.language.name))
        });
        rows
    }

    pub fn files(&self, language: &str) -> Vec<&FileStat> {
        let Some(snapshot) = &self.snapshot else {
            return Vec::new();
        };
        let mut rows: Vec<&FileStat> = snapshot.files.iter().filter(|f| f.language.name == language).collect();
        rows.sort_by(|a, b| {
            let primary = match self.sort {
                SortKey::Name | SortKey::Files => a.path.cmp(&b.path),
                key => counts_key(&a.counts, key).cmp(&counts_key(&b.counts, key)),
            };
            self.directed(primary).then(a.path.cmp(&b.path))
        });
        rows
    }

    fn directed(&self, ordering: Ordering) -> Ordering {
        if self.ascending { ordering } else { ordering.reverse() }
    }

    fn row_count(&self) -> usize {
        match self.view {
            View::Languages => self.languages().len(),
            View::Files { language } => self.files(language).len(),
        }
    }

    fn clamp_selection(&mut self) {
        let count = self.row_count();
        let selected = self.table.selected().unwrap_or(0);
        self.table.select(Some(selected.min(count.saturating_sub(1))));
    }

    pub fn focus_next(&mut self) {
        self.focus = match self.focus {
            Focus::Table => Focus::Activity,
            Focus::Activity => Focus::Table,
        };
        if self.focus == Focus::Activity && self.activity.selected().is_none() && !self.changes.is_empty() {
            self.activity.select(Some(0));
        }
    }

    pub fn move_selection(&mut self, offset: isize) {
        match self.focus {
            Focus::Table => {
                let selected = step(self.table.selected(), offset, self.row_count());
                self.table.select(selected);
            }
            Focus::Activity => {
                let selected = step(self.activity.selected(), offset, self.changes.len());
                self.activity.select(selected);
            }
        }
    }

    pub fn select_first(&mut self) {
        match self.focus {
            Focus::Table => self.table.select(Some(0)),
            Focus::Activity if !self.changes.is_empty() => self.activity.select(Some(0)),
            Focus::Activity => {}
        }
    }

    pub fn select_last(&mut self) {
        match self.focus {
            Focus::Table => self.table.select(Some(self.row_count().saturating_sub(1))),
            Focus::Activity if !self.changes.is_empty() => self.activity.select(Some(self.changes.len() - 1)),
            Focus::Activity => {}
        }
    }

    pub fn cycle_sort(&mut self) {
        self.sort = self.sort.next();
        self.ascending = self.sort == SortKey::Name;
    }

    pub fn reverse_sort(&mut self) {
        self.ascending = !self.ascending;
    }

    pub fn enter(&mut self) {
        match self.focus {
            Focus::Table => self.open_selected_language(),
            Focus::Activity => self.open_selected_change(),
        }
    }

    fn open_selected_language(&mut self) {
        if self.view != View::Languages {
            return;
        }
        let selected = self.table.selected().unwrap_or(0);
        let Some(language) = self.languages().get(selected).map(|stat| stat.language.name) else {
            return;
        };
        self.languages_view_selection = selected;
        self.view = View::Files { language };
        self.table.select(Some(0));
    }

    fn open_selected_change(&mut self) {
        let Some(change) = self.activity.selected().and_then(|index| self.changes.get(index)) else {
            return;
        };
        if change.kind == ChangeKind::Removed {
            return;
        }
        let (language, path) = (change.language, self.root.join(&change.path));
        let Some(row) = self.files(language).iter().position(|file| file.path == path) else {
            return;
        };
        if self.view == View::Languages {
            self.languages_view_selection = self.table.selected().unwrap_or(0);
        }
        self.view = View::Files { language };
        self.table.select(Some(row));
        self.focus = Focus::Table;
    }

    pub fn back(&mut self) {
        if self.focus == Focus::Activity {
            self.focus = Focus::Table;
            return;
        }
        if self.view == View::Languages {
            return;
        }
        self.view = View::Languages;
        self.table.select(Some(self.languages_view_selection));
        self.clamp_selection();
    }

    fn shift_activity_selection(&mut self, inserted: usize) {
        if self.changes.is_empty() {
            self.activity.select(None);
            return;
        }
        if let Some(selected) = self.activity.selected() {
            self.activity
                .select(Some((selected + inserted).min(self.changes.len() - 1)));
        }
    }
}

fn step(selected: Option<usize>, offset: isize, count: usize) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let target = selected.unwrap_or(0) as isize + offset;
    Some(target.clamp(0, count as isize - 1) as usize)
}

fn counts_key(counts: &LineCounts, key: SortKey) -> u64 {
    match key {
        SortKey::Comment => counts.comment,
        SortKey::Blank => counts.blank,
        _ => counts.code,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::language::{PYTHON, RUST};

    fn file(path: &str, language: &'static crate::language::Language, code: u64) -> FileStat {
        FileStat {
            path: PathBuf::from("/repo").join(path),
            language,
            counts: LineCounts {
                code,
                ..LineCounts::default()
            },
        }
    }

    fn snapshot(files: Vec<FileStat>) -> Snapshot {
        Snapshot::from_files(files, 0, Duration::ZERO)
    }

    fn app_with(files: Vec<FileStat>) -> App {
        let mut app = App::new(PathBuf::from("/repo"));
        app.apply_snapshot(snapshot(files), Instant::now());
        app
    }

    #[test]
    fn records_added_modified_and_removed_files() {
        let mut app = app_with(vec![file("a.rs", &RUST, 10), file("b.rs", &RUST, 5)]);

        app.apply_snapshot(
            snapshot(vec![file("a.rs", &RUST, 12), file("c.py", &PYTHON, 3)]),
            Instant::now(),
        );

        let summary: Vec<(String, ChangeKind, i64)> = app
            .changes
            .iter()
            .map(|c| (c.path.display().to_string(), c.kind, c.code_delta))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("a.rs".to_string(), ChangeKind::Modified, 2),
                ("b.rs".to_string(), ChangeKind::Removed, -5),
                ("c.py".to_string(), ChangeKind::Added, 3),
            ]
        );
    }

    #[test]
    fn first_snapshot_is_the_session_baseline() {
        let mut app = app_with(vec![file("a.rs", &RUST, 10)]);
        assert!(app.changes.is_empty());

        app.apply_snapshot(snapshot(vec![file("a.rs", &RUST, 14)]), Instant::now());

        assert_eq!(app.session_delta("Rust", 14), 4);
        assert_eq!(app.total_session_delta(), 4);
    }

    #[test]
    fn reset_session_clears_activity_and_moves_the_baseline() {
        let mut app = app_with(vec![file("a.rs", &RUST, 10)]);
        app.apply_snapshot(snapshot(vec![file("a.rs", &RUST, 14)]), Instant::now());

        app.reset_session();

        assert!(app.changes.is_empty());
        assert_eq!(app.session_delta("Rust", 14), 0);
        assert_eq!(app.total_session_delta(), 0);

        app.apply_snapshot(snapshot(vec![file("a.rs", &RUST, 15)]), Instant::now());
        assert_eq!(app.total_session_delta(), 1);
        assert_eq!(app.changes.len(), 1);
    }

    #[test]
    fn sorts_languages_by_selected_key() {
        let mut app = app_with(vec![
            file("a.rs", &RUST, 10),
            file("b.py", &PYTHON, 20),
            file("c.py", &PYTHON, 1),
        ]);
        let names = |app: &App| app.languages().iter().map(|s| s.language.name).collect::<Vec<_>>();

        assert_eq!(names(&app), ["Python", "Rust"]);
        app.reverse_sort();
        assert_eq!(names(&app), ["Rust", "Python"]);
        app.sort = SortKey::Name;
        app.ascending = true;
        assert_eq!(names(&app), ["Python", "Rust"]);
    }

    #[test]
    fn drilling_into_a_language_and_back_restores_the_selection() {
        let mut app = app_with(vec![file("a.rs", &RUST, 10), file("b.py", &PYTHON, 20)]);
        app.move_selection(1);

        app.enter();
        assert_eq!(app.view, View::Files { language: "Rust" });
        assert_eq!(app.table.selected(), Some(0));

        app.back();
        assert_eq!(app.view, View::Languages);
        assert_eq!(app.table.selected(), Some(1));
    }

    #[test]
    fn tab_moves_focus_between_table_and_activity() {
        let mut app = app_with(vec![file("a.rs", &RUST, 10)]);
        app.apply_snapshot(snapshot(vec![file("a.rs", &RUST, 11)]), Instant::now());

        app.focus_next();
        assert_eq!(app.focus, Focus::Activity);
        assert_eq!(app.activity.selected(), Some(0));

        app.focus_next();
        assert_eq!(app.focus, Focus::Table);
    }

    #[test]
    fn arrows_move_only_the_focused_panel() {
        let mut app = app_with(vec![file("a.rs", &RUST, 10), file("b.py", &PYTHON, 20)]);
        app.apply_snapshot(
            snapshot(vec![file("a.rs", &RUST, 11), file("b.py", &PYTHON, 21)]),
            Instant::now(),
        );
        app.focus_next();

        app.move_selection(1);

        assert_eq!(app.activity.selected(), Some(1));
        assert_eq!(app.table.selected(), Some(0));
    }

    #[test]
    fn opening_a_change_shows_its_file_and_focuses_the_table() {
        let mut app = app_with(vec![
            file("a.rs", &RUST, 10),
            file("b.rs", &RUST, 5),
            file("c.py", &PYTHON, 20),
        ]);
        app.apply_snapshot(
            snapshot(vec![
                file("a.rs", &RUST, 10),
                file("b.rs", &RUST, 7),
                file("c.py", &PYTHON, 20),
            ]),
            Instant::now(),
        );
        app.focus_next();

        app.enter();

        assert_eq!(app.focus, Focus::Table);
        assert_eq!(app.view, View::Files { language: "Rust" });
        let selected = app.files("Rust")[app.table.selected().unwrap()].path.clone();
        assert_eq!(selected, PathBuf::from("/repo/b.rs"));
    }

    #[test]
    fn opening_a_removed_file_does_nothing() {
        let mut app = app_with(vec![file("a.rs", &RUST, 10), file("b.rs", &RUST, 5)]);
        app.apply_snapshot(snapshot(vec![file("a.rs", &RUST, 10)]), Instant::now());
        app.focus_next();

        app.enter();

        assert_eq!(app.focus, Focus::Activity);
        assert_eq!(app.view, View::Languages);
    }

    #[test]
    fn activity_selection_follows_its_entry_when_new_changes_arrive() {
        let mut app = app_with(vec![file("a.rs", &RUST, 10), file("b.rs", &RUST, 5)]);
        app.apply_snapshot(
            snapshot(vec![file("a.rs", &RUST, 11), file("b.rs", &RUST, 5)]),
            Instant::now(),
        );
        app.focus_next();

        app.apply_snapshot(
            snapshot(vec![file("a.rs", &RUST, 11), file("b.rs", &RUST, 6)]),
            Instant::now(),
        );

        let selected = &app.changes[app.activity.selected().unwrap()];
        assert_eq!(selected.path, PathBuf::from("a.rs"));
    }

    #[test]
    fn selection_stays_in_range_when_rows_disappear() {
        let mut app = app_with(vec![file("a.rs", &RUST, 10), file("b.py", &PYTHON, 20)]);
        app.select_last();

        app.apply_snapshot(snapshot(vec![file("a.rs", &RUST, 10)]), Instant::now());

        assert_eq!(app.table.selected(), Some(0));
    }
}

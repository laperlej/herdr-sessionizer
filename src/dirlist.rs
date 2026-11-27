use std::collections::HashSet;

use crate::filter::{self, Match};

#[derive(Debug, Default)]
pub struct DirList {
    unique: HashSet<String>,
    dirs: Vec<String>,
    cursor: usize,
    search_term: String,
    filtered: Vec<Match>,
}

impl DirList {
    pub fn update_dirs(&mut self, dirs: Vec<String>) {
        for dir in dirs {
            if self.unique.insert(dir.clone()) {
                self.dirs.push(dir);
            }
        }
        self.dirs.sort_by(|a, b| b.cmp(a));
        self.filter();
    }

    pub fn filtered(&self) -> &[Match] {
        &self.filtered
    }

    pub fn total(&self) -> usize {
        self.dirs.len()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn handle_up(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn handle_down(&mut self) {
        self.cursor = (self.cursor + 1).min(self.last_index());
    }

    pub fn handle_half_page_up(&mut self, rows: usize) {
        self.cursor = self.cursor.saturating_sub(rows / 2);
    }

    pub fn handle_half_page_down(&mut self, rows: usize) {
        self.cursor = self.cursor.saturating_add(rows / 2).min(self.last_index());
    }

    pub fn selected(&self) -> Option<&str> {
        self.filtered.get(self.cursor).map(|m| m.text.as_str())
    }

    pub fn set_search_term(&mut self, search_term: &str) {
        self.search_term = search_term.to_string();
        self.filter();
    }

    /// First row to draw so the cursor stays centred once the list is taller than the view.
    pub fn scroll_offset(&self, rows: usize) -> usize {
        self.cursor
            .saturating_sub(rows.saturating_sub(1) / 2)
            .min(self.filtered.len().saturating_sub(rows))
    }

    fn last_index(&self) -> usize {
        self.filtered.len().saturating_sub(1)
    }

    fn filter(&mut self) {
        self.filtered = filter::fuzzy_filter(&self.dirs, &self.search_term);
        self.cursor = self.last_index();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(dirs: &[&str]) -> DirList {
        let mut list = DirList::default();
        list.update_dirs(dirs.iter().map(|d| d.to_string()).collect());
        list
    }

    #[test]
    fn sorts_descending_and_selects_last() {
        let list = list(&["/a", "/c", "/b"]);
        let texts: Vec<&str> = list.filtered().iter().map(|m| m.text.as_str()).collect();
        assert_eq!(texts, ["/c", "/b", "/a"]);
        assert_eq!(list.selected(), Some("/a"));
    }

    #[test]
    fn deduplicates_across_updates() {
        let mut list = list(&["/a", "/b"]);
        list.update_dirs(vec!["/b".into(), "/c".into()]);
        assert_eq!(list.total(), 3);
    }

    #[test]
    fn cursor_stays_in_bounds() {
        let mut list = list(&["/a", "/b", "/c"]);
        list.handle_down();
        assert_eq!(list.cursor(), 2);
        for _ in 0..5 {
            list.handle_up();
        }
        assert_eq!(list.cursor(), 0);
        list.handle_half_page_down(100);
        assert_eq!(list.cursor(), 2);
        list.handle_half_page_up(4);
        assert_eq!(list.cursor(), 0);
    }

    #[test]
    fn search_resets_cursor_to_best_match() {
        let mut list = list(&["/x/alpha", "/x/beta", "/x/gamma"]);
        list.handle_up();
        list.set_search_term("bet");
        assert_eq!(list.selected(), Some("/x/beta"));
    }

    #[test]
    fn empty_list_has_no_selection() {
        let mut list = list(&[]);
        list.handle_down();
        list.handle_up();
        assert_eq!(list.selected(), None);
    }

    #[test]
    fn scroll_offset_centres_cursor() {
        let dirs: Vec<String> = (0..20).map(|i| format!("/{i:02}")).collect();
        let mut list = DirList::default();
        list.update_dirs(dirs);
        assert_eq!(list.scroll_offset(5), 15);
        for _ in 0..10 {
            list.handle_up();
        }
        assert_eq!(list.scroll_offset(5), 7);
    }
}

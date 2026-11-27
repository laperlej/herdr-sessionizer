use std::collections::HashMap;
use std::path::PathBuf;

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout as Areas, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::Frame;

use crate::dirlist::DirList;
use crate::filter::Match;
use crate::herdr::{AgentStatus, Workspace};
use crate::paths;
use crate::textinput::TextInput;

// Palette indices rather than RGB so the picker follows the user's terminal theme.
const ACCENT: Color = Color::LightBlue;
const MATCH: Color = Color::LightGreen;
const SELECTED_BG: Color = Color::Indexed(236);
const DIM: Color = Color::DarkGray;

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Quit,
    Open(PathBuf),
}

#[derive(Default)]
pub struct App {
    dirlist: DirList,
    input: TextInput,
    workspaces: HashMap<String, Workspace>,
    error: Option<String>,
    list_rows: usize,
}

impl App {
    pub fn new(dirs: Vec<PathBuf>) -> Self {
        let mut app = Self::default();
        app.dirlist
            .update_dirs(dirs.iter().map(|d| paths::contract(d)).collect());
        app
    }

    pub fn set_workspaces(&mut self, workspaces: Vec<Workspace>) {
        self.workspaces.clear();
        for workspace in workspaces {
            self.workspaces
                .entry(workspace.label.clone())
                .or_insert(workspace);
        }
    }

    pub fn set_error(&mut self, error: Option<String>) {
        self.error = error;
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> Action {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => return Action::Quit,
            KeyCode::Char('c' | 'd') if ctrl => return Action::Quit,
            KeyCode::Up | KeyCode::BackTab => self.dirlist.handle_up(),
            KeyCode::Char('p') if ctrl => self.dirlist.handle_up(),
            KeyCode::Down | KeyCode::Tab => self.dirlist.handle_down(),
            KeyCode::Char('n') if ctrl => self.dirlist.handle_down(),
            KeyCode::PageUp => self.dirlist.handle_half_page_up(self.list_rows),
            KeyCode::PageDown => self.dirlist.handle_half_page_down(self.list_rows),
            KeyCode::Enter => {
                if let Some(selected) = self.dirlist.selected() {
                    return Action::Open(paths::expand(selected));
                }
            }
            KeyCode::Backspace => {
                self.input.handle_backspace();
                self.dirlist.set_search_term(&self.input.text());
            }
            KeyCode::Char('w') if ctrl => {
                self.input.handle_delete_word();
                self.dirlist.set_search_term(&self.input.text());
            }
            KeyCode::Char(c) if !ctrl && !key.modifiers.contains(KeyModifiers::ALT) => {
                self.input.handle_char(c);
                self.dirlist.set_search_term(&self.input.text());
            }
            _ => {}
        }
        Action::None
    }

    pub fn render(&mut self, frame: &mut Frame) {
        let [_, list_area, message_area, prompt_area] = Areas::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(frame.area());
        self.list_rows = list_area.height as usize;
        self.render_list(frame, list_area);
        if let Some(error) = &self.error {
            frame.render_widget(
                Line::from(format!(" {error}")).style(Style::new().fg(Color::Red)),
                message_area,
            );
        }
        self.render_prompt(frame, prompt_area);
    }

    fn render_list(&self, frame: &mut Frame, area: Rect) {
        let rows = area.height as usize;
        let matches = self.dirlist.filtered();
        let from = self.dirlist.scroll_offset(rows);
        let shown = &matches[from..matches.len().min(from + rows)];
        // Drawn bottom-up like fzf: short lists sit just above the prompt.
        let top = area.y + (rows - shown.len()) as u16;
        for (offset, item) in shown.iter().enumerate() {
            let index = from + offset;
            let row = Rect::new(area.x, top + offset as u16, area.width, 1);
            self.render_row(frame, row, item, index == self.dirlist.cursor());
        }
    }

    fn render_row(&self, frame: &mut Frame, row: Rect, item: &Match, selected: bool) {
        let base = if selected {
            Style::new().bg(SELECTED_BG).add_modifier(Modifier::BOLD)
        } else {
            Style::new()
        };
        let marker = if selected {
            Span::styled("▌ ", base.fg(ACCENT))
        } else {
            Span::raw("  ")
        };
        let mut spans = vec![marker];
        spans.extend(highlight(item, base));
        let badge = self.badge(&item.text);
        let used: usize = spans.iter().map(Span::width).sum();
        let badge_width: usize = badge.iter().map(Span::width).sum();
        let gap = (row.width as usize).saturating_sub(used + badge_width + 1);
        spans.push(Span::styled(" ".repeat(gap), base));
        spans.extend(badge.into_iter().map(|span| span.patch_style(base)));
        spans.push(Span::styled(" ", base));
        frame.render_widget(Line::from(spans).style(base), row);
    }

    fn badge(&self, display: &str) -> Vec<Span<'static>> {
        let name = paths::workspace_name(&paths::expand(display));
        let Some(workspace) = self.workspaces.get(&name) else {
            return Vec::new();
        };
        let (glyph, word, color) = status_badge(workspace.agent_status);
        let mut spans = Vec::new();
        if workspace.focused {
            spans.push(Span::styled("current ", Style::new().fg(DIM)));
        }
        spans.push(Span::styled(format!("{glyph} "), Style::new().fg(color)));
        spans.push(Span::styled(word, Style::new().fg(DIM)));
        spans
    }

    fn render_prompt(&self, frame: &mut Frame, area: Rect) {
        let text = self.input.text();
        let count = format!(
            "{}/{} ",
            self.dirlist.filtered().len(),
            self.dirlist.total()
        );
        let used = 2 + text.chars().count() + 1;
        let gap = (area.width as usize).saturating_sub(used + count.len());
        let line = Line::from(vec![
            Span::styled("> ", Style::new().fg(ACCENT).add_modifier(Modifier::BOLD)),
            Span::raw(text.clone()),
            Span::raw(" ".repeat(gap + 1)),
            Span::styled(count, Style::new().fg(DIM)),
        ]);
        frame.render_widget(line, area);
        frame.set_cursor_position(Position::new(
            area.x + 2 + text.chars().count() as u16,
            area.y,
        ));
    }
}

/// The folder name is what becomes the workspace, so it stands out from its parent path.
fn highlight(item: &Match, base: Style) -> Vec<Span<'static>> {
    let name_start = item
        .text
        .trim_end_matches('/')
        .rfind('/')
        .map_or(0, |slash| item.text[..=slash].chars().count());
    item.text
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let style = if item.positions.binary_search(&i).is_ok() {
                base.fg(MATCH).add_modifier(Modifier::BOLD)
            } else if i < name_start {
                base.fg(DIM)
            } else {
                base
            };
            Span::styled(c.to_string(), style)
        })
        .collect()
}

/// The glyphs herdr's sidebar uses, in the palette colours its `terminal` theme uses,
/// so a status reads the same in both.
fn status_badge(status: AgentStatus) -> (&'static str, &'static str, Color) {
    match status {
        AgentStatus::Blocked => ("●", "blocked", Color::Red),
        AgentStatus::Working => ("●", "working", Color::Yellow),
        AgentStatus::Done => ("●", "done", Color::Cyan),
        AgentStatus::Idle => ("○", "idle", Color::Green),
        AgentStatus::Unknown => ("·", "open", DIM),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn ctrl(c: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL)
    }

    fn app() -> App {
        App::new(vec![
            PathBuf::from("/src/alpha"),
            PathBuf::from("/src/beta"),
            PathBuf::from("/src/gamma"),
        ])
    }

    fn workspace(label: &str, status: AgentStatus, focused: bool) -> Workspace {
        Workspace {
            workspace_id: format!("id-{label}"),
            label: label.into(),
            focused,
            agent_status: status,
        }
    }

    fn type_text(app: &mut App, text: &str) {
        for c in text.chars() {
            app.handle_key(key(KeyCode::Char(c)));
        }
    }

    fn screen(app: &mut App, width: u16, height: u16) -> Vec<String> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| app.render(frame)).unwrap();
        let buffer = terminal.backend().buffer();
        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn enter_opens_bottom_row_first() {
        assert_eq!(
            app().handle_key(key(KeyCode::Enter)),
            Action::Open(PathBuf::from("/src/alpha"))
        );
    }

    #[test]
    fn navigation_keys_move_the_cursor() {
        let mut app = app();
        for k in [key(KeyCode::Up), key(KeyCode::BackTab), ctrl('n')] {
            app.handle_key(k);
        }
        assert_eq!(
            app.handle_key(key(KeyCode::Enter)),
            Action::Open(PathBuf::from("/src/beta"))
        );
    }

    #[test]
    fn typing_filters_and_ctrl_w_clears() {
        let mut app = app();
        type_text(&mut app, "gam");
        assert_eq!(
            app.handle_key(key(KeyCode::Enter)),
            Action::Open(PathBuf::from("/src/gamma"))
        );
        app.handle_key(ctrl('w'));
        assert_eq!(app.dirlist.filtered().len(), 3);
    }

    #[test]
    fn no_match_means_enter_does_nothing() {
        let mut app = app();
        type_text(&mut app, "zzz");
        assert_eq!(app.handle_key(key(KeyCode::Enter)), Action::None);
    }

    #[test]
    fn quit_keys() {
        for k in [key(KeyCode::Esc), ctrl('d'), ctrl('c')] {
            assert_eq!(app().handle_key(k), Action::Quit);
        }
    }

    #[test]
    fn draws_list_above_prompt_with_count() {
        let mut app = app();
        let lines = screen(&mut app, 40, 8);
        assert_eq!(lines[3], "  /src/gamma");
        assert_eq!(lines[4], "  /src/beta");
        assert_eq!(lines[5], "▌ /src/alpha");
        assert!(lines[7].starts_with("> "));
        assert!(lines[7].ends_with("3/3"));
    }

    #[test]
    fn open_workspaces_get_a_status_badge() {
        let mut app = app();
        app.set_workspaces(vec![
            workspace("beta", AgentStatus::Blocked, false),
            workspace("gamma", AgentStatus::Unknown, true),
        ]);
        let lines = screen(&mut app, 40, 8);
        assert!(lines[4].ends_with("● blocked"), "{:?}", lines[4]);
        assert!(lines[3].ends_with("current · open"), "{:?}", lines[3]);
        assert_eq!(lines[5], "▌ /src/alpha");
    }

    #[test]
    fn error_is_shown_above_prompt() {
        let mut app = app();
        app.set_error(Some("boom".into()));
        assert_eq!(screen(&mut app, 40, 8)[6], " boom");
    }
}

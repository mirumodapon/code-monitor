use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Cell, HighlightSpacing, List, ListItem, Padding, Paragraph, Row, Table};

use crate::app::{App, Change, ChangeKind, Focus, SortKey, View};
use crate::counter::LineCounts;
use crate::language::Language;

const ACCENT: Color = Color::Rgb(137, 180, 250);
const MUTED: Color = Color::Rgb(127, 132, 156);
const BORDER: Color = Color::Rgb(69, 71, 90);
const SELECTED_BG: Color = Color::Rgb(49, 50, 68);
const UNFOCUSED_SELECTED_BG: Color = Color::Rgb(36, 37, 50);
const CODE: Color = Color::Rgb(166, 227, 161);
const COMMENT: Color = Color::Rgb(137, 220, 235);
const BLANK: Color = Color::Rgb(166, 173, 200);
const ADDED: Color = Color::Rgb(166, 227, 161);
const REMOVED: Color = Color::Rgb(243, 139, 168);
const MODIFIED: Color = Color::Rgb(249, 226, 175);

const RECENT_HIGHLIGHT: Duration = Duration::from_secs(3);
const WIDE_LAYOUT_MIN_WIDTH: u16 = 128;
const ACTIVITY_WIDTH: u16 = 44;
const SHARE_BAR_WIDTH: usize = 12;

pub fn draw(frame: &mut Frame, app: &mut App, now: Instant) {
    let [header, cards, composition, body, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(4),
        Constraint::Length(3),
        Constraint::Min(6),
        Constraint::Length(1),
    ])
    .areas(frame.area());

    draw_header(frame, app, header, now);
    draw_cards(frame, app, cards);
    draw_composition(frame, app, composition);

    if body.width >= WIDE_LAYOUT_MIN_WIDTH {
        let [table, activity] =
            Layout::horizontal([Constraint::Fill(1), Constraint::Length(ACTIVITY_WIDTH)]).areas(body);
        draw_table(frame, app, table, now);
        draw_activity(frame, app, activity, now);
    } else {
        let [table, activity] = Layout::vertical([Constraint::Fill(3), Constraint::Length(8)]).areas(body);
        draw_table(frame, app, table, now);
        draw_activity(frame, app, activity, now);
    }

    draw_footer(frame, app, footer);
}

fn panel(title: &str) -> Block<'_> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(BORDER))
        .padding(Padding::horizontal(1))
        .title(Line::from(format!(" {title} ")).fg(ACCENT).bold())
}

fn focusable_panel(title: &str, focused: bool) -> Block<'_> {
    if focused {
        panel(title)
            .border_type(BorderType::Thick)
            .border_style(Style::new().fg(ACCENT))
    } else {
        panel(title).title_style(Style::new().fg(MUTED).not_bold())
    }
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect, now: Instant) {
    let title = Line::from(vec![
        Span::styled(" ◆ code-monitor ", Style::new().fg(Color::Black).bg(ACCENT).bold()),
        Span::raw("  "),
        Span::styled(app.root.display().to_string(), Style::new().fg(MUTED)),
    ]);

    let status = if app.scanning {
        Span::styled("◌ scanning", Style::new().fg(MODIFIED))
    } else if app.watching {
        Span::styled("● live", Style::new().fg(ADDED).bold())
    } else {
        Span::styled("○ not watching", Style::new().fg(MUTED))
    };
    let mut right = vec![status];
    if let (Some(updated), Some(snapshot)) = (app.updated_at, &app.snapshot) {
        right.push(Span::styled(
            format!(
                "  updated {} · {} reread in {}ms ",
                ago(now.duration_since(updated)),
                plural(snapshot.recounted as u64, "file"),
                snapshot.duration.as_millis()
            ),
            Style::new().fg(MUTED),
        ));
    }

    frame.render_widget(Paragraph::new(title), area);
    frame.render_widget(Paragraph::new(Line::from(right)).alignment(Alignment::Right), area);
}

fn draw_cards(frame: &mut Frame, app: &App, area: Rect) {
    let total = app.snapshot.as_ref().map(|s| s.total).unwrap_or_default();
    let files = app.snapshot.as_ref().map_or(0, |s| s.file_count());
    let lines = total.total();
    let session = app.total_session_delta();

    let cards = [
        ("Files", files, ACCENT, plural(languages_count(app) as u64, "language")),
        ("Code", total.code, CODE, format!("{} this session", signed(session))),
        (
            "Comment",
            total.comment,
            COMMENT,
            format!("{} of lines", percent(total.comment, lines)),
        ),
        (
            "Blank",
            total.blank,
            BLANK,
            format!("{} of lines", percent(total.blank, lines)),
        ),
        ("Lines", lines, Color::White, comment_ratio(&total)),
    ];
    let areas = Layout::horizontal([Constraint::Fill(1); 5]).split(area);
    for ((title, value, color, caption), area) in cards.into_iter().zip(areas.iter()) {
        let text = vec![
            Line::from(thousands(value)).fg(color).bold(),
            Line::from(caption).fg(MUTED),
        ];
        frame.render_widget(Paragraph::new(text).block(panel(title)), *area);
    }
}

fn draw_composition(frame: &mut Frame, app: &App, area: Rect) {
    let block = panel("Composition");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let Some(snapshot) = &app.snapshot else {
        return;
    };
    let width = inner.width as u64;
    let total_code = snapshot.total.code.max(1);
    let mut spans = Vec::new();
    let mut used = 0;
    for (index, stat) in snapshot.languages.iter().enumerate() {
        let remaining = width - used;
        let is_last = index + 1 == snapshot.languages.len();
        let share = if is_last {
            remaining
        } else {
            (stat.counts.code * width / total_code).min(remaining)
        };
        if share == 0 {
            continue;
        }
        used += share;
        let label = fit_label(stat.language.name, share as usize);
        spans.push(Span::styled(
            label,
            Style::new().bg(language_color(stat.language)).fg(Color::Black),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);
}

fn draw_table(frame: &mut Frame, app: &mut App, area: Rect, now: Instant) {
    let recent: Vec<&Change> = recent_changes(app, now).collect();
    let header_style = Style::new().fg(ACCENT).bold();
    let sort = app.sort;
    let arrow = if app.ascending { "▲" } else { "▼" };
    let heading = |label: &str, key: SortKey| {
        if key == sort {
            format!("{label} {arrow}")
        } else {
            label.to_string()
        }
    };

    let (title, header, rows, widths) = match app.view {
        View::Languages => {
            let total_code = app.snapshot.as_ref().map_or(0, |s| s.total.code);
            let header = Row::new([
                Cell::from(heading("Language", SortKey::Name)),
                Cell::from(Line::from(heading("Files", SortKey::Files)).right_aligned()),
                Cell::from(Line::from(heading("Blank", SortKey::Blank)).right_aligned()),
                Cell::from(Line::from(heading("Comment", SortKey::Comment)).right_aligned()),
                Cell::from(Line::from(heading("Code", SortKey::Code)).right_aligned()),
                Cell::from(Line::from("Session").right_aligned()),
                Cell::from("Share of code"),
            ]);
            let rows: Vec<Row> = app
                .languages()
                .into_iter()
                .map(|stat| {
                    let color = language_color(stat.language);
                    let delta = app.session_delta(stat.language.name, stat.counts.code);
                    let row = Row::new([
                        Cell::from(Line::from(vec![
                            Span::styled("● ", Style::new().fg(color)),
                            Span::raw(stat.language.name),
                        ])),
                        number(stat.files, Color::White),
                        number(stat.counts.blank, BLANK),
                        number(stat.counts.comment, COMMENT),
                        number(stat.counts.code, CODE).bold(),
                        Cell::from(delta_line(delta)),
                        Cell::from(share_bar(stat.counts.code, total_code, color)),
                    ]);
                    highlight_if(row, recent.iter().any(|c| c.language == stat.language.name))
                })
                .collect();
            let widths = vec![
                Constraint::Min(14),
                Constraint::Length(7),
                Constraint::Length(8),
                Constraint::Length(9),
                Constraint::Length(9),
                Constraint::Length(8),
                Constraint::Length(SHARE_BAR_WIDTH as u16 + 7),
            ];
            ("Languages".to_string(), header, rows, widths)
        }
        View::Files { language } => {
            let header = Row::new([
                Cell::from(heading("File", SortKey::Name)),
                Cell::from(Line::from(heading("Blank", SortKey::Blank)).right_aligned()),
                Cell::from(Line::from(heading("Comment", SortKey::Comment)).right_aligned()),
                Cell::from(Line::from(heading("Code", SortKey::Code)).right_aligned()),
                Cell::from(Line::from("Lines").right_aligned()),
            ]);
            let files = app.files(language);
            let title = format!("{language} · {}", plural(files.len() as u64, "file"));
            let rows: Vec<Row> = files
                .into_iter()
                .map(|file| {
                    let changed = recent.iter().any(|c| app.relative(&file.path) == c.path);
                    let row = Row::new([
                        Cell::from(app.relative(&file.path).display().to_string()),
                        number(file.counts.blank, BLANK),
                        number(file.counts.comment, COMMENT),
                        number(file.counts.code, CODE).bold(),
                        number(file.counts.total(), Color::White),
                    ]);
                    highlight_if(row, changed)
                })
                .collect();
            let widths = vec![
                Constraint::Min(24),
                Constraint::Length(8),
                Constraint::Length(9),
                Constraint::Length(9),
                Constraint::Length(9),
            ];
            (title, header, rows, widths)
        }
    };

    let empty = rows.is_empty();
    let focused = app.focus == Focus::Table;
    let table = Table::new(rows, widths)
        .header(header.style(header_style).bottom_margin(1))
        .column_spacing(1)
        .row_highlight_style(selection_style(focused))
        .highlight_symbol(if focused { "▌ " } else { "  " })
        .highlight_spacing(HighlightSpacing::Always)
        .block(focusable_panel(&title, focused));
    frame.render_stateful_widget(table, area, &mut app.table);

    if empty {
        let message = if app.scanning {
            "Scanning…"
        } else {
            "No source files found"
        };
        let inner = panel("").inner(area);
        let [_, middle, _] =
            Layout::vertical([Constraint::Fill(1), Constraint::Length(1), Constraint::Fill(1)]).areas(inner);
        frame.render_widget(Paragraph::new(message).fg(MUTED).alignment(Alignment::Center), middle);
    }
}

fn draw_activity(frame: &mut Frame, app: &mut App, area: Rect, now: Instant) {
    let focused = app.focus == Focus::Activity;
    let block = focusable_panel("Activity", focused);
    let inner = block.inner(area);

    if app.changes.is_empty() {
        frame.render_widget(block, area);
        let hint = if app.watching {
            "Watching for changes…"
        } else {
            "No changes yet"
        };
        frame.render_widget(Paragraph::new(hint).fg(MUTED), inner);
        return;
    }

    let path_width = (inner.width as usize).saturating_sub(2);
    let items: Vec<ListItem> = app
        .changes
        .iter()
        .map(|change| {
            let (symbol, color) = match change.kind {
                ChangeKind::Added => ("+", ADDED),
                ChangeKind::Modified => ("~", MODIFIED),
                ChangeKind::Removed => ("-", REMOVED),
            };
            let age = format!("{:>4} ", ago(now.duration_since(change.at)));
            let delta = format!(" {}", signed(change.code_delta));
            let reserved = age.len() + 2 + delta.len();
            let path = truncate_start(&change.path.display().to_string(), path_width.saturating_sub(reserved));
            ListItem::new(Line::from(vec![
                Span::styled(age, Style::new().fg(MUTED)),
                Span::styled(format!("{symbol} "), Style::new().fg(color).bold()),
                Span::raw(path),
                Span::styled(delta, Style::new().fg(delta_color(change.code_delta))),
            ]))
        })
        .collect();
    let list = List::new(items)
        .block(block)
        .highlight_style(if focused { selection_style(true) } else { Style::new() })
        .highlight_symbol(if focused { "▌ " } else { "  " })
        .highlight_spacing(HighlightSpacing::Always);
    frame.render_stateful_widget(list, area, &mut app.activity);
}

fn selection_style(focused: bool) -> Style {
    if focused {
        Style::new().bg(SELECTED_BG).add_modifier(Modifier::BOLD)
    } else {
        Style::new().bg(UNFOCUSED_SELECTED_BG)
    }
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    let mut keys = vec![("tab", "focus"), ("↑↓", "move")];
    match (app.focus, &app.view) {
        (Focus::Activity, _) => keys.extend([("⏎", "open file"), ("esc", "back")]),
        (Focus::Table, View::Languages) => keys.push(("⏎", "files")),
        (Focus::Table, View::Files { .. }) => keys.push(("esc", "back")),
    }
    keys.extend([
        ("s", "sort"),
        ("S", "reverse"),
        ("r", "rescan"),
        ("x", "reset"),
        ("q", "quit"),
    ]);

    let mut spans = Vec::new();
    for (key, action) in keys {
        spans.push(Span::styled(
            format!(" {key} "),
            Style::new().fg(Color::Black).bg(MUTED),
        ));
        spans.push(Span::styled(format!(" {action}  "), Style::new().fg(MUTED)));
    }
    spans.push(Span::styled(
        format!("sorted by {}", app.sort.label()),
        Style::new().fg(BORDER),
    ));
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn recent_changes(app: &App, now: Instant) -> impl Iterator<Item = &Change> {
    app.changes
        .iter()
        .take_while(move |change| now.duration_since(change.at) < RECENT_HIGHLIGHT)
}

fn highlight_if(row: Row<'_>, highlighted: bool) -> Row<'_> {
    if highlighted {
        row.style(Style::new().bg(Color::Rgb(62, 56, 40)))
    } else {
        row
    }
}

fn number(value: u64, color: Color) -> Cell<'static> {
    Cell::from(Line::from(thousands(value)).right_aligned().fg(color))
}

fn delta_line(delta: i64) -> Line<'static> {
    if delta == 0 {
        Line::from("·").right_aligned().fg(BORDER)
    } else {
        Line::from(signed(delta)).right_aligned().fg(delta_color(delta))
    }
}

fn delta_color(delta: i64) -> Color {
    match delta.signum() {
        1 => ADDED,
        -1 => REMOVED,
        _ => MUTED,
    }
}

fn share_bar(value: u64, total: u64, color: Color) -> Line<'static> {
    const EIGHTHS: [&str; 8] = ["", "▏", "▎", "▍", "▌", "▋", "▊", "▉"];
    let ratio = if total == 0 { 0.0 } else { value as f64 / total as f64 };
    let eighths = (ratio * (SHARE_BAR_WIDTH * 8) as f64).round() as usize;
    let mut bar = "█".repeat(eighths / 8);
    bar.push_str(EIGHTHS[eighths % 8]);
    let padding = SHARE_BAR_WIDTH.saturating_sub(bar.chars().count());
    Line::from(vec![
        Span::styled(bar, Style::new().fg(color)),
        Span::styled("·".repeat(padding), Style::new().fg(BORDER)),
        Span::styled(format!(" {:>5.1}%", ratio * 100.0), Style::new().fg(MUTED)),
    ])
}

fn language_color(language: &Language) -> Color {
    let (r, g, b) = language.color;
    let luminance = 0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64;
    if luminance >= 90.0 {
        return Color::Rgb(r, g, b);
    }
    let lift = |channel: u8| channel + (255 - channel) / 2;
    Color::Rgb(lift(r), lift(g), lift(b))
}

fn fit_label(name: &str, width: usize) -> String {
    let name_width = name.chars().count();
    if width >= name_width + 2 {
        format!("{:^width$}", name)
    } else {
        " ".repeat(width)
    }
}

fn truncate_start(text: &str, width: usize) -> String {
    let length = text.chars().count();
    if length <= width {
        return text.to_string();
    }
    if width <= 1 {
        return "…".chars().take(width).collect();
    }
    let tail: String = text.chars().skip(length - (width - 1)).collect();
    format!("…{tail}")
}

fn languages_count(app: &App) -> usize {
    app.snapshot.as_ref().map_or(0, |s| s.languages.len())
}

fn comment_ratio(counts: &LineCounts) -> String {
    let lines_of_code_and_comments = counts.code + counts.comment;
    format!("{} commented", percent(counts.comment, lines_of_code_and_comments))
}

fn percent(part: u64, whole: u64) -> String {
    if whole == 0 {
        return "0%".to_string();
    }
    format!("{:.1}%", part as f64 * 100.0 / whole as f64)
}

fn signed(value: i64) -> String {
    match value.signum() {
        1 => format!("+{}", thousands(value as u64)),
        -1 => format!("-{}", thousands(value.unsigned_abs())),
        _ => "±0".to_string(),
    }
}

fn plural(count: u64, noun: &str) -> String {
    if count == 1 {
        format!("1 {noun}")
    } else {
        format!("{} {noun}s", thousands(count))
    }
}

fn thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

fn ago(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    match seconds {
        0..=4 => "now".to_string(),
        5..=59 => format!("{seconds}s"),
        60..=3599 => format!("{}m", seconds / 60),
        _ => format!("{}h", seconds / 3600),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;

    use super::*;
    use crate::scan::{FileStat, Snapshot};

    #[test]
    fn formats_numbers_with_thousands_separators() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(signed(-1200), "-1,200");
    }

    #[test]
    fn truncates_long_paths_from_the_start() {
        assert_eq!(truncate_start("src/deeply/nested/file.rs", 10), "…d/file.rs");
        assert_eq!(truncate_start("short.rs", 10), "short.rs");
    }

    #[test]
    fn renders_language_rows_and_totals() {
        let mut app = App::new(PathBuf::from("/repo"));
        let files = vec![FileStat {
            path: PathBuf::from("/repo/main.rs"),
            language: &crate::language::RUST,
            counts: LineCounts {
                blank: 1,
                comment: 2,
                code: 1234,
            },
        }];
        app.apply_snapshot(Snapshot::from_files(files, 1, Duration::ZERO), Instant::now());
        let mut terminal = Terminal::new(TestBackend::new(130, 30)).unwrap();

        terminal.draw(|frame| draw(frame, &mut app, Instant::now())).unwrap();

        let screen: String = terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect();
        assert!(screen.contains("Rust"));
        assert!(screen.contains("1,234"));
        assert!(screen.contains("100.0%"));
    }
}

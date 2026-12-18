use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use crate::app::AppState;
use crate::model::{LogLevel, LogPane};

use super::theme::Theme;
use super::widgets::panel;

pub fn render(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    render_pane(frame, area, theme, &app.single, true, true);
}

pub fn render_pane(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    pane: &LogPane,
    active: bool,
    focused_chrome: bool,
) {
    let inner_height = area.height.saturating_sub(2) as usize;
    let visible = pane.filtered_indices();
    let top = if pane.follow {
        visible.len().saturating_sub(inner_height.max(1))
    } else {
        pane.scroll_top
            .min(visible.len().saturating_sub(inner_height.max(1)))
    };
    let current = pane.current_hit_line();
    let mut lines = Vec::new();
    for index in visible.iter().skip(top).take(inner_height.max(1)) {
        if let Some(line) = pane.lines.get(*index) {
            lines.push(paint_line(
                theme,
                pane,
                &line.text,
                line.level,
                line.ts,
                current == Some(*index),
            ));
        }
    }
    if lines.is_empty() {
        let waiting = if pane.previous && pane.closed {
            "no previous logs"
        } else if pane.closed {
            "stream closed"
        } else if pane.search_only && pane.search_active() {
            if pane.search_error.is_empty() {
                "no matches"
            } else {
                "invalid search"
            }
        } else if pane.pod.is_empty() {
            "no pod selected"
        } else {
            "waiting for logs…"
        };
        lines.push(Line::from(Span::styled(
            waiting.to_string(),
            Style::default().fg(theme.faint),
        )));
    }
    let mut paragraph =
        Paragraph::new(lines).block(log_block(theme, pane, active && focused_chrome));
    if pane.wrap {
        paragraph = paragraph.wrap(Wrap { trim: false });
    }
    frame.render_widget(paragraph, area);
}

fn log_block<'a>(theme: &Theme, pane: &LogPane, active: bool) -> ratatui::widgets::Block<'a> {
    let follow = if pane.follow { "follow" } else { "paused" };
    let prev = if pane.previous { " · previous" } else { "" };
    let closed = if pane.closed { " · closed" } else { "" };
    let title = format!(
        " {} {follow}{prev}{}{closed} ",
        pane.title(),
        pane.search_label()
    );
    panel(
        Line::from(vec![
            Span::styled(
                title,
                Style::default()
                    .fg(if active { theme.cyan } else { theme.muted })
                    .add_modifier(Modifier::BOLD),
            ),
            level_flag(pane.show_error, "E", Color::Red),
            Span::raw(" "),
            level_flag(pane.show_warn, "W", Color::Yellow),
            Span::raw(" "),
            level_flag(pane.show_info, "I", theme.teal),
            Span::raw(" "),
            level_flag(pane.show_debug, "D", theme.faint),
            Span::raw(" "),
        ]),
        theme,
        active,
    )
}

fn level_flag(on: bool, letter: &str, color: Color) -> Span<'static> {
    if on {
        Span::styled(
            letter.to_string(),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )
    } else {
        Span::styled(letter.to_string(), Style::default().fg(Color::DarkGray))
    }
}

fn paint_line(
    theme: &Theme,
    pane: &LogPane,
    text: &str,
    level: LogLevel,
    ts: Option<chrono::DateTime<chrono::Utc>>,
    current: bool,
) -> Line<'static> {
    let base = match level {
        LogLevel::Error => Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        LogLevel::Warn => Style::default().fg(Color::Yellow),
        LogLevel::Info => Style::default().fg(theme.text),
        LogLevel::Debug => Style::default().fg(theme.faint),
        LogLevel::Unknown => Style::default().fg(theme.muted),
    };
    let hit = Style::default()
        .fg(theme.highlight_fg)
        .bg(theme.highlight_bg)
        .add_modifier(Modifier::BOLD);
    let mut spans = Vec::new();
    if current {
        spans.push(Span::styled(
            "▸ ".to_string(),
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD),
        ));
    }
    if pane.show_ts
        && let Some(ts) = ts
    {
        spans.push(Span::styled(
            format!("{} ", ts.format("%H:%M:%S%.3f")),
            Style::default().fg(theme.faint),
        ));
    }
    spans.extend(highlight_spans(text, base, &pane.search_ranges(text), hit));
    Line::from(spans)
}

fn char_boundary(text: &str, index: usize) -> usize {
    let mut index = index.min(text.len());
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn highlight_spans(
    text: &str,
    base: Style,
    ranges: &[(usize, usize)],
    hit: Style,
) -> Vec<Span<'static>> {
    if ranges.is_empty() {
        return vec![Span::styled(text.to_string(), base)];
    }
    let mut spans = Vec::new();
    let mut last = 0;
    for (start, end) in ranges {
        let start = char_boundary(text, *start);
        let end = char_boundary(text, *end).max(start);
        if start > last {
            spans.push(Span::styled(text[last..start].to_string(), base));
        }
        if end > start {
            spans.push(Span::styled(text[start..end].to_string(), hit));
        }
        last = end;
    }
    if last < text.len() {
        spans.push(Span::styled(text[last..].to_string(), base));
    }
    if spans.is_empty() {
        spans.push(Span::styled(text.to_string(), base));
    }
    spans
}

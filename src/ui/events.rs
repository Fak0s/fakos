use ratatui::Frame;
use ratatui::layout::{Constraint, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Cell, Row};

use crate::app::AppState;
use crate::model::format_age;

use super::theme::Theme;
use super::widgets::{draw_table, empty_state, panel_with_right};

pub fn render(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let indices = app.filtered_events();
    if indices.is_empty() {
        let message = if !app.connected {
            "Waiting for the cluster…"
        } else if app.filter.is_empty() {
            "No events in this namespace"
        } else {
            "No events match the filter"
        };
        empty_state(frame, area, theme, "events", message);
        return;
    }
    let warnings = indices
        .iter()
        .filter_map(|index| app.events.get(*index))
        .filter(|event| event.type_.eq_ignore_ascii_case("Warning"))
        .count();
    let rows = indices
        .iter()
        .enumerate()
        .filter_map(|(row_index, index)| {
            let event = app.events.get(*index)?;
            let warning = event.type_.eq_ignore_ascii_case("Warning");
            let type_style = if warning {
                Style::default()
                    .fg(ratatui::style::Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(ratatui::style::Color::Green)
            };
            let row = Row::new(vec![
                Cell::from(Span::styled(event.type_.clone(), type_style)),
                Cell::from(Span::styled(
                    event.reason.clone(),
                    Style::default().fg(theme.cyan),
                )),
                Cell::from(Span::styled(
                    event.object.clone(),
                    Style::default().fg(theme.text),
                )),
                Cell::from(Span::styled(
                    event.namespace.clone(),
                    Style::default().fg(theme.muted),
                )),
                Cell::from(event.count.to_string()),
                Cell::from(Span::styled(
                    event.created.map(format_age).unwrap_or_else(|| "-".into()),
                    Style::default().fg(theme.faint),
                )),
                Cell::from(Span::styled(
                    event.message.clone(),
                    Style::default().fg(theme.muted),
                )),
            ]);
            Some(if row_index != app.event_cursor && row_index % 2 == 1 {
                row.style(Style::default().bg(theme.elevated))
            } else {
                row
            })
        })
        .collect();
    let right = if warnings > 0 {
        format!(" {warnings} warnings ")
    } else {
        format!(" {} ", indices.len())
    };
    draw_table(
        frame,
        area,
        panel_with_right(
            Line::from(Span::styled(
                " events ",
                Style::default()
                    .fg(theme.mauve)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                right,
                Style::default().fg(if warnings > 0 {
                    theme.peach
                } else {
                    theme.faint
                }),
            )),
            theme,
            true,
        ),
        &[
            "TYPE",
            "REASON",
            "OBJECT",
            "NAMESPACE",
            "COUNT",
            "AGE",
            "MESSAGE",
        ],
        rows,
        &[
            Constraint::Length(9),
            Constraint::Length(22),
            Constraint::Min(18),
            Constraint::Length(14),
            Constraint::Length(6),
            Constraint::Length(5),
            Constraint::Min(24),
        ],
        Some(app.event_cursor.min(indices.len().saturating_sub(1))),
        theme,
    );
}

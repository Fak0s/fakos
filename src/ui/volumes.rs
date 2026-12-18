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
    let indices = app.filtered_volumes();
    if indices.is_empty() {
        let message = if !app.connected {
            "Waiting for the cluster…"
        } else if app.filter.is_empty() {
            "No volumes, claims, classes, or drives"
        } else {
            "Nothing matches the filter"
        };
        empty_state(frame, area, theme, "storage", message);
        return;
    }
    let rows = indices
        .iter()
        .enumerate()
        .filter_map(|(row_index, index)| {
            let row = app.volumes.get(*index)?;
            let kind_style = match row.kind.as_str() {
                "PVC" => Style::default().fg(theme.cyan).add_modifier(Modifier::BOLD),
                "PV" => Style::default().fg(theme.teal).add_modifier(Modifier::BOLD),
                "Class" => Style::default().fg(theme.mauve),
                "Drive" => Style::default()
                    .fg(theme.peach)
                    .add_modifier(Modifier::BOLD),
                _ => Style::default().fg(theme.faint),
            };
            let rendered = Row::new(vec![
                Cell::from(Span::styled(row.kind.clone(), kind_style)),
                Cell::from(Span::styled(
                    row.namespace.clone(),
                    Style::default().fg(theme.muted),
                )),
                Cell::from(Span::styled(
                    row.name.clone(),
                    Style::default().fg(theme.text),
                )),
                Cell::from(Span::styled(
                    row.status.clone(),
                    status_style(theme, &row.status),
                )),
                Cell::from(Span::styled(
                    row.capacity.clone(),
                    Style::default().fg(theme.cyan),
                )),
                Cell::from(row.access.clone()),
                Cell::from(Span::styled(
                    row.class_name.clone(),
                    Style::default().fg(theme.muted),
                )),
                Cell::from(Span::styled(
                    row.detail.clone(),
                    Style::default().fg(theme.text),
                )),
                Cell::from(Span::styled(
                    row.created.map(format_age).unwrap_or_else(|| "-".into()),
                    Style::default().fg(theme.faint),
                )),
            ]);
            Some(if row_index != app.volume_cursor && row_index % 2 == 1 {
                rendered.style(Style::default().bg(theme.elevated))
            } else {
                rendered
            })
        })
        .collect();
    draw_table(
        frame,
        area,
        panel_with_right(
            Line::from(Span::styled(
                " storage ",
                Style::default()
                    .fg(theme.mauve)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!(" {} ", indices.len()),
                Style::default().fg(theme.faint),
            )),
            theme,
            true,
        ),
        &[
            "KIND",
            "NAMESPACE",
            "NAME",
            "STATUS",
            "SIZE",
            "ACCESS",
            "CLASS",
            "VOLUME / NODE",
            "AGE",
        ],
        rows,
        &[
            Constraint::Length(6),
            Constraint::Length(14),
            Constraint::Min(16),
            Constraint::Length(10),
            Constraint::Length(8),
            Constraint::Length(12),
            Constraint::Length(16),
            Constraint::Min(18),
            Constraint::Length(6),
        ],
        Some(app.volume_cursor.min(indices.len().saturating_sub(1))),
        theme,
    );
}

fn status_style(theme: &Theme, status: &str) -> Style {
    match status {
        "Bound" | "Available" | "Attached" | "Default" | "Attach" => Style::default()
            .fg(ratatui::style::Color::Green)
            .add_modifier(Modifier::BOLD),
        "Pending" | "Released" | "Detached" | "Class" | "Mount" => {
            Style::default().fg(ratatui::style::Color::Yellow)
        }
        "Lost" | "Failed" | "Error" => Style::default()
            .fg(ratatui::style::Color::Red)
            .add_modifier(Modifier::BOLD),
        _ => Style::default().fg(theme.text),
    }
}

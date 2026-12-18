use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Cell, Row};

use crate::app::{ApiFocus, AppState};
use crate::model::format_age;

use super::theme::Theme;
use super::widgets::{draw_table, empty_state, panel_with_right};

pub fn render(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let kinds = app.filtered_api_kinds();
    if !app.api_ready {
        let message = if !app.connected {
            "Waiting for the cluster…"
        } else {
            "Discovering APIs…"
        };
        empty_state(frame, area, theme, "resources", message);
        return;
    }
    if kinds.is_empty() && app.api_kinds.is_empty() {
        empty_state(frame, area, theme, "resources", "No listable APIs");
        return;
    }
    let panes =
        Layout::horizontal([Constraint::Percentage(42), Constraint::Percentage(58)]).split(area);
    render_kinds(frame, panes[0], app, theme, &kinds);
    render_objects(frame, panes[1], app, theme);
}

fn render_kinds(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme, indices: &[usize]) {
    let focused = app.api_focus == ApiFocus::Kinds;
    let title = if app.api_crd_only {
        " custom resources "
    } else {
        " resources "
    };
    if indices.is_empty() {
        let message = if app.filter.is_empty() {
            "No custom resources in this cluster"
        } else {
            "Nothing matches the filter"
        };
        empty_state(frame, area, theme, title.trim(), message);
        return;
    }
    let rows = indices
        .iter()
        .enumerate()
        .filter_map(|(row_index, index)| {
            let kind = app.api_kinds.get(*index)?;
            let marker = if kind.crd { "crd" } else { "api" };
            let marker_style = if kind.crd {
                Style::default()
                    .fg(theme.peach)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.faint)
            };
            let rendered = Row::new(vec![
                Cell::from(Span::styled(marker, marker_style)),
                Cell::from(Span::styled(
                    kind.kind.clone(),
                    Style::default().fg(theme.text),
                )),
                Cell::from(Span::styled(
                    kind.group_label(),
                    Style::default().fg(theme.muted),
                )),
                Cell::from(Span::styled(
                    kind.scope_label(),
                    Style::default().fg(theme.faint),
                )),
            ]);
            Some(
                if focused && row_index != app.api_cursor && row_index % 2 == 1 {
                    rendered.style(Style::default().bg(theme.elevated))
                } else {
                    rendered
                },
            )
        })
        .collect();
    draw_table(
        frame,
        area,
        panel_with_right(
            Line::from(Span::styled(
                title,
                Style::default()
                    .fg(theme.mauve)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!(" {} ", indices.len()),
                Style::default().fg(theme.faint),
            )),
            theme,
            focused,
        ),
        &["", "KIND", "API", "SCOPE"],
        rows,
        &[
            Constraint::Length(4),
            Constraint::Min(14),
            Constraint::Min(16),
            Constraint::Length(10),
        ],
        focused.then_some(app.api_cursor.min(indices.len().saturating_sub(1))),
        theme,
    );
}

fn render_objects(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let focused = app.api_focus == ApiFocus::Objects;
    let kind = app.selected_api_kind();
    let title = kind
        .map(|kind| format!(" {} ", kind.kind))
        .unwrap_or_else(|| " objects ".into());
    let indices = app.filtered_api_objects();
    if indices.is_empty() {
        let message = if kind.is_none() {
            "Select a kind"
        } else if app.api_loading {
            "Loading objects…"
        } else if app.filter.is_empty() {
            "No objects"
        } else {
            "Nothing matches the filter"
        };
        empty_state(frame, area, theme, title.trim(), message);
        return;
    }
    let rows = indices
        .iter()
        .enumerate()
        .filter_map(|(row_index, index)| {
            let row = app.api_objects.get(*index)?;
            let rendered = Row::new(vec![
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
                    row.created.map(format_age).unwrap_or_else(|| "-".into()),
                    Style::default().fg(theme.faint),
                )),
            ]);
            Some(
                if focused && row_index != app.api_object_cursor && row_index % 2 == 1 {
                    rendered.style(Style::default().bg(theme.elevated))
                } else {
                    rendered
                },
            )
        })
        .collect();
    draw_table(
        frame,
        area,
        panel_with_right(
            Line::from(Span::styled(
                title,
                Style::default().fg(theme.cyan).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!(" {} ", indices.len()),
                Style::default().fg(theme.faint),
            )),
            theme,
            focused,
        ),
        &["NAMESPACE", "NAME", "STATUS", "AGE"],
        rows,
        &[
            Constraint::Length(16),
            Constraint::Min(18),
            Constraint::Length(14),
            Constraint::Length(6),
        ],
        focused.then_some(app.api_object_cursor.min(indices.len().saturating_sub(1))),
        theme,
    );
}

fn status_style(theme: &Theme, status: &str) -> Style {
    let lower = status.to_ascii_lowercase();
    if matches!(
        status,
        "Ready" | "Running" | "Active" | "Bound" | "Available" | "Succeeded" | "Valid"
    ) || lower == "true"
    {
        Style::default()
            .fg(ratatui::style::Color::Green)
            .add_modifier(Modifier::BOLD)
    } else if lower.contains("fail")
        || lower.contains("error")
        || lower.contains("denied")
        || lower.contains("expir")
        || status == "NotReady"
    {
        Style::default()
            .fg(ratatui::style::Color::Red)
            .add_modifier(Modifier::BOLD)
    } else if lower.contains("pend") || lower == "processing" || status == "-" {
        if status == "-" {
            Style::default().fg(theme.faint)
        } else {
            Style::default().fg(ratatui::style::Color::Yellow)
        }
    } else {
        Style::default().fg(theme.text)
    }
}

mod api;
mod certs;
mod debug;
mod events;
mod header;
mod log_compare;
mod logs;
mod modals;
mod nodes;
mod pods;
mod services;
mod theme;
mod volumes;
mod widgets;
mod workloads;

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout};

use crate::app::{AppState, Mode};
use crate::model::View;

use theme::{Theme, colors};
use widgets::footer;

pub fn render(frame: &mut Frame, app: &AppState) {
    let theme = colors(&app.theme);
    let area = frame.area();
    widgets::fill_bg(frame, area, theme);
    let searching = app.mode == Mode::Filter && app.log_searching();
    let chunks = if searching {
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(area)
    } else {
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
        ])
        .split(area)
    };
    header::render(frame, chunks[0], chunks[1], app, theme);
    let canvas = if searching {
        search_bar(frame, chunks[2], app, theme);
        chunks[3]
    } else {
        chunks[2]
    };
    let footer_area = if searching { chunks[4] } else { chunks[3] };
    match app.mode {
        Mode::Logs => logs::render(frame, canvas, app, theme),
        Mode::Describe => debug::render(frame, canvas, app, theme),
        Mode::Filter if app.showing_single_logs() => logs::render(frame, canvas, app, theme),
        _ => match app.view {
            View::Pods => pods::render(frame, canvas, app, theme),
            View::Workloads => workloads::render(frame, canvas, app, theme),
            View::Nodes => nodes::render(frame, canvas, app, theme),
            View::Services => services::render(frame, canvas, app, theme),
            View::Events => events::render(frame, canvas, app, theme),
            View::LogCompare => log_compare::render(frame, canvas, app, theme),
            View::Storage => volumes::render(frame, canvas, app, theme),
            View::Certs => certs::render(frame, canvas, app, theme),
            View::Resources => api::render(frame, canvas, app, theme),
        },
    }
    footer(frame, footer_area, theme, hints(app));
    modals::render(frame, area, app, theme);
    if let Some(toast) = &app.toast {
        widgets::toast(frame, area, theme, toast.kind, &toast.text);
    }
    if theme::rains(&app.theme) {
        widgets::matrix_rain(frame, area, app.rain_tick);
    }
}

fn hints(app: &AppState) -> &'static [(&'static str, &'static str)] {
    match app.mode {
        Mode::Logs => &[
            ("/", "Search"),
            ("n/N", "Next"),
            ("f", "Follow"),
            ("p", "Prev logs"),
            ("w", "Wrap"),
            ("1-4", "Levels"),
            ("esc", "Back"),
            ("q", "Quit"),
        ],
        Mode::Describe => &[
            ("j/k", "Scroll"),
            ("tab", "Spec/Events"),
            ("p", "Previous logs"),
            ("!", "Cmd"),
            ("esc", "Back"),
            ("q", "Quit"),
        ],
        Mode::Normal if app.view == View::Resources => &[
            ("j/k", "Move"),
            ("tab", "Pane"),
            ("enter", "Open"),
            ("C", "CRDs"),
            ("/", "Filter"),
            ("Y", "YAML"),
            (":", "Kubectl"),
            ("q", "Quit"),
        ],
        Mode::Normal if app.view == View::LogCompare => &[
            ("←→", "Pane"),
            ("tab", "Cycle"),
            ("f", "Follow"),
            ("s", "Sync"),
            ("v", "Layout"),
            ("/", "Search"),
            ("n/N", "Next"),
            ("+", "Add"),
            ("x", "Close"),
            ("y", "Export"),
            ("esc", "Pods"),
            ("q", "Quit"),
        ],
        Mode::Help => &[("esc", "Close"), ("q", "Quit")],
        Mode::Settings => &[("j/k", "Preview"), ("enter", "Keep"), ("esc", "Close")],
        Mode::Filter if app.log_searching() => &[
            ("↑↓", "Next"),
            ("enter", "Keep"),
            ("esc", "Cancel"),
            ("^r", "Regex"),
            ("^t", "Case"),
            ("^o", "Only"),
        ],
        Mode::Filter => &[("enter", "Apply"), ("esc", "Cancel")],
        Mode::Contexts | Mode::Namespaces | Mode::AddPane => {
            &[("enter", "Select"), ("ctrl-f", "Pin"), ("esc", "Close")]
        }
        Mode::PortForward => &[
            ("enter", "Start"),
            ("x", "Stop"),
            ("tab", "Field"),
            ("esc", "Close"),
        ],
        Mode::Debug => &[("enter", "Attach"), ("tab", "List"), ("esc", "Close")],
        Mode::Command => &[("enter", "Run"), ("esc", "Cancel")],
        Mode::CommandOutput => &[("j/k", "Scroll"), ("g/G", "Top/End"), ("esc", "Close")],
        Mode::PickContainer => &[("enter", "Choose"), ("esc", "Close")],
        Mode::Normal => &[
            ("c", "Context"),
            ("n", "Namespace"),
            ("l", "Logs"),
            ("L", "Compare"),
            ("d", "Describe"),
            ("e", "Shell"),
            ("!", "In pod"),
            (":", "Kubectl"),
            ("p", "PortFwd"),
            ("S", "Theme"),
            ("?", "Help"),
            ("q", "Quit"),
        ],
    }
}

fn search_bar(frame: &mut Frame, area: ratatui::layout::Rect, app: &AppState, theme: &Theme) {
    use ratatui::style::{Modifier, Style};
    use ratatui::text::{Line, Span};
    use ratatui::widgets::Paragraph;

    let scope = if app.filter_target == crate::app::FilterTarget::Highlight {
        "all panes"
    } else {
        "this log"
    };
    let line = Line::from(vec![
        Span::styled(
            format!(" / {}█ ", app.filter_draft),
            Style::default()
                .fg(theme.accent_fg)
                .bg(theme.highlight_bg)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(
                "  {}  ·  {scope}  ·  ↑↓ next match",
                app.log_search_status()
            ),
            Style::default().fg(theme.text).bg(theme.header_bg),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(line).style(Style::default().bg(theme.header_bg)),
        area,
    );
}

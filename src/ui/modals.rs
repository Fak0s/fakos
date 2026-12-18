use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{List, ListItem, ListState, Paragraph, Wrap};

use crate::app::{AppState, CommandKind, Mode};
use crate::model::DEBUG_IMAGES;

use super::theme::Theme;
use super::widgets::{centered, clear_popup, highlighted, popup};

pub fn render(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    match app.mode {
        Mode::Contexts => fuzzy_modal(
            frame,
            area,
            theme,
            "Contexts",
            "type to filter · enter switch · ctrl-f pin · esc close",
            &app.contexts,
            app,
            true,
        ),
        Mode::Namespaces => {
            let items = namespace_items(app);
            fuzzy_modal(
                frame,
                area,
                theme,
                "Namespaces",
                "type to filter · enter switch · esc close",
                &items,
                app,
                false,
            );
        }
        Mode::AddPane => {
            let items = app.pods.iter().map(|pod| pod.key()).collect::<Vec<_>>();
            fuzzy_modal(
                frame,
                area,
                theme,
                "Add log pane",
                "type to filter · enter add · esc close",
                &items,
                app,
                false,
            );
        }
        Mode::PickContainer => container_modal(frame, area, app, theme),
        Mode::Help => help_modal(frame, area, theme),
        Mode::Settings => settings_modal(frame, area, app, theme),
        Mode::PortForward => forward_modal(frame, area, app, theme),
        Mode::Debug => debug_modal(frame, area, app, theme),
        Mode::Command => command_modal(frame, area, app, theme),
        Mode::CommandOutput => command_output_modal(frame, area, app, theme),
        _ => {}
    }
}

fn namespace_items(app: &AppState) -> Vec<String> {
    let mut items = vec!["All Namespaces".to_string()];
    items.extend(app.namespaces.iter().cloned());
    items
}

#[allow(clippy::too_many_arguments)]
fn fuzzy_modal(
    frame: &mut Frame,
    area: Rect,
    theme: &Theme,
    title: &str,
    hint: &str,
    items: &[String],
    app: &AppState,
    contexts: bool,
) {
    let rect = centered(area, 60, 50);
    clear_popup(frame, rect);
    let block = popup(title, theme);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if inner.height < 3 {
        return;
    }
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .split(inner);
    let query = if app.modal_query.is_empty() {
        "type to search".to_string()
    } else {
        app.modal_query.clone()
    };
    let query_style = if app.modal_query.is_empty() {
        Style::default().fg(theme.faint)
    } else {
        Style::default().fg(theme.cyan).add_modifier(Modifier::BOLD)
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(format!(" ▸ {query}"), query_style))),
        chunks[0],
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            hint.to_string(),
            Style::default().fg(theme.faint),
        ))),
        chunks[1],
    );
    let normal = Style::default().fg(theme.text);
    let hit = Style::default().fg(theme.cyan).add_modifier(Modifier::BOLD);
    let list_items = app
        .modal_hits
        .iter()
        .filter_map(|found| {
            let label = items.get(found.index)?;
            let mut spans = Vec::new();
            if contexts {
                let favorite = app.favorites.iter().any(|item| item == label);
                spans.push(Span::styled(
                    if favorite { "★ " } else { "  " },
                    Style::default().fg(theme.peach),
                ));
            }
            let line = highlighted(label, &found.indices, normal, hit);
            spans.extend(line.spans);
            if contexts && label == &app.context {
                spans.push(Span::styled("  current", Style::default().fg(theme.teal)));
            }
            if !contexts && app.mode == Mode::Namespaces {
                let current = if app.namespace == "*" {
                    label == "All Namespaces"
                } else {
                    label == &app.namespace
                };
                if current {
                    spans.push(Span::styled("  current", Style::default().fg(theme.teal)));
                }
            }
            Some(ListItem::new(Line::from(spans)))
        })
        .collect::<Vec<_>>();
    let list = List::new(list_items)
        .highlight_style(
            Style::default()
                .bg(theme.selection)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▌");
    let mut state = ListState::default();
    if !app.modal_hits.is_empty() {
        state.select(Some(app.modal_cursor.min(app.modal_hits.len() - 1)));
    }
    frame.render_stateful_widget(list, chunks[2], &mut state);
}

fn container_modal(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let rect = centered(area, 50, 40);
    clear_popup(frame, rect);
    let title = format!("{} / {}", app.pick_namespace_label(), app.pick_pod_label());
    let block = popup(
        if app.pick_previous_logs() {
            "Choose container · previous logs"
        } else {
            "Choose container"
        },
        theme,
    );
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if inner.height < 2 {
        return;
    }
    let chunks = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).split(inner);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            title,
            Style::default().fg(theme.cyan).add_modifier(Modifier::BOLD),
        ))),
        chunks[0],
    );
    let items = app
        .pick_containers()
        .iter()
        .map(|name| {
            ListItem::new(Line::from(Span::styled(
                name.clone(),
                Style::default().fg(theme.text),
            )))
        })
        .collect::<Vec<_>>();
    let list = List::new(items)
        .highlight_style(
            Style::default()
                .bg(theme.selection)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▌");
    let mut state = ListState::default();
    if !app.pick_containers().is_empty() {
        state.select(Some(app.modal_cursor.min(app.pick_containers().len() - 1)));
    }
    frame.render_stateful_widget(list, chunks[1], &mut state);
}

fn command_modal(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let kubectl = app.command_kind == CommandKind::Kubectl;
    let rect = centered(area, 70, 28);
    clear_popup(frame, rect);
    let block = popup(if kubectl { "kubectl" } else { "Run in pod" }, theme);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if inner.height < 4 {
        return;
    }
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .split(inner);
    let target = if kubectl {
        format!("{} · {}", app.context, app.namespace_label())
    } else if app.command_container.is_empty() {
        format!("{}/{}", app.command_namespace, app.command_pod)
    } else {
        format!(
            "{}/{} · {}",
            app.command_namespace, app.command_pod, app.command_container
        )
    };
    let hint = if kubectl {
        "get pods, describe, logs… · enter runs · esc cancels"
    } else {
        "runs in the container · enter runs · esc cancels"
    };
    let draft = if kubectl {
        &app.kubectl_draft
    } else {
        &app.command_draft
    };
    let shown = if kubectl && !draft.trim_start().starts_with("kubectl") {
        if draft.is_empty() {
            "kubectl ".to_string()
        } else {
            format!("kubectl {draft}")
        }
    } else {
        draft.clone()
    };
    let shown = tail_chars(&shown, chunks[2].width.saturating_sub(4) as usize);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            target,
            Style::default().fg(theme.cyan).add_modifier(Modifier::BOLD),
        ))),
        chunks[0],
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            hint,
            Style::default().fg(theme.faint),
        ))),
        chunks[1],
    );
    let prompt = if kubectl { "" } else { "$ " };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                prompt,
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(shown, Style::default().fg(theme.text)),
            Span::styled("▌", Style::default().fg(theme.accent)),
        ])),
        chunks[2],
    );
}

fn command_output_modal(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let rect = centered(area, 80, 70);
    clear_popup(frame, rect);
    let title = match (app.command_kind, app.command_running) {
        (CommandKind::Kubectl, true) => "kubectl · running",
        (CommandKind::Kubectl, false) => "kubectl · done",
        (CommandKind::Pod, true) => "Pod command · running",
        (CommandKind::Pod, false) => "Pod command · done",
    };
    let block = popup(title, theme);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if inner.height < 3 {
        return;
    }
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .split(inner);
    let shown = tail_chars(
        if app.command_shown.is_empty() {
            &app.command_draft
        } else {
            &app.command_shown
        },
        chunks[0].width.saturating_sub(4) as usize,
    );
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                " $ ",
                Style::default()
                    .fg(theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(shown, Style::default().fg(theme.text)),
        ])),
        chunks[0],
    );
    let height = chunks[1].height as usize;
    let start = app.command_scroll.min(app.command_lines.len());
    let lines: Vec<Line> = if app.command_lines.is_empty() {
        vec![Line::from(Span::styled(
            if app.command_running {
                "running…"
            } else {
                ""
            },
            Style::default().fg(theme.faint),
        ))]
    } else {
        app.command_lines
            .iter()
            .skip(start)
            .take(height.max(1))
            .map(|line| Line::from(Span::styled(line.clone(), Style::default().fg(theme.text))))
            .collect()
    };
    frame.render_widget(Paragraph::new(lines), chunks[1]);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "j k scroll · esc closes and stops the command",
            Style::default().fg(theme.faint),
        ))),
        chunks[2],
    );
}

fn tail_chars(text: &str, width: usize) -> String {
    let width = width.max(1);
    let count = text.chars().count();
    if count <= width {
        return text.to_string();
    }
    text.chars().skip(count - width).collect()
}

fn settings_modal(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let rect = centered(area, 52, 62);
    clear_popup(frame, rect);
    let block = popup("Settings", theme);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if inner.height < 3 {
        return;
    }
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .split(inner);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " Theme",
            Style::default()
                .fg(theme.mauve)
                .add_modifier(Modifier::BOLD),
        ))),
        chunks[0],
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            " j/k preview the screen · enter keeps it",
            Style::default().fg(theme.faint),
        ))),
        chunks[1],
    );
    let themes = crate::theme::all();
    let items = themes
        .iter()
        .map(|spec| {
            let current = spec.id == app.theme;
            let mark = if current { "●" } else { "○" };
            let mut spans = vec![
                Span::styled(
                    format!(" {mark} "),
                    Style::default()
                        .fg(spec.colors.accent)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    spec.name.to_string(),
                    Style::default().fg(theme.text).add_modifier(if current {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
                ),
                Span::styled(format!("  {}", spec.id), Style::default().fg(theme.faint)),
            ];
            if spec.rain {
                spans.push(Span::styled("  rain", Style::default().fg(theme.teal)));
            }
            ListItem::new(Line::from(spans))
        })
        .collect::<Vec<_>>();
    let list = List::new(items)
        .highlight_style(
            Style::default()
                .bg(theme.selection)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▌");
    let mut state = ListState::default();
    if !themes.is_empty() {
        state.select(Some(app.settings_cursor.min(themes.len() - 1)));
    }
    frame.render_stateful_widget(list, chunks[2], &mut state);
}

fn help_modal(frame: &mut Frame, area: Rect, theme: &Theme) {
    let rect = centered(area, 78, 80);
    clear_popup(frame, rect);
    let lines = vec![
        section(theme, "Navigate"),
        help_row(theme, "1-9 / F1-F9", "switch tabs"),
        help_row(
            theme,
            "9",
            "resources: every API, tab switches panes, Y opens YAML",
        ),
        help_row(theme, "j k  ↑ ↓", "move"),
        help_row(theme, "g G  Home End", "top and bottom"),
        help_row(theme, "ctrl-d  ctrl-u", "half page"),
        help_row(theme, "h  ←  →", "previous / next tab"),
        help_row(theme, "/", "filter the current list"),
        section(theme, "Cluster"),
        help_row(theme, "c", "fuzzy context switch"),
        help_row(theme, "n", "fuzzy namespace switch, including All"),
        help_row(theme, "ctrl-f", "pin a context while the switcher is open"),
        help_row(theme, "S", "settings, pick a theme"),
        help_row(theme, "T", "next theme"),
        section(theme, "Pods"),
        help_row(theme, "space", "select for log compare"),
        help_row(
            theme,
            "l",
            "stream logs, previous instance after a crash restart",
        ),
        help_row(theme, "L", "compare 2–4 selected pods"),
        help_row(theme, "d", "describe + events"),
        help_row(theme, "e", "shell in the pod, ctrl-] returns"),
        help_row(theme, ":", "kubectl, using this context and namespace"),
        help_row(theme, "!", "run a command inside the selected pod"),
        help_row(theme, "p", "port-forward"),
        help_row(theme, "D", "ephemeral debug container"),
        help_row(theme, "Y", "open YAML in $EDITOR"),
        section(theme, "Logs"),
        help_row(
            theme,
            "/",
            "search logs as you type: words, \"phrase\", a|b",
        ),
        help_row(
            theme,
            "↑ ↓",
            "next / previous match while the search bar is open",
        ),
        help_row(
            theme,
            "n N",
            "next / previous match, including every compare pane",
        ),
        help_row(theme, "ctrl-r t o", "regex, match case, hide other lines"),
        help_row(
            theme,
            "f  p  t  w",
            "follow, previous instance, timestamps, wrap",
        ),
        help_row(theme, "1 2 3 4", "toggle error, warn, info, debug"),
        help_row(theme, "[ ]", "previous / next container, including init"),
        help_row(theme, "← →", "neighbor pane, then the next tab"),
        help_row(theme, "tab  h l", "cycle compare panes"),
        help_row(theme, "s  v", "sync timestamps, grid or columns"),
        help_row(theme, "/", "search every open pane"),
        help_row(theme, "+  x  y", "add pane, close pane, export"),
        section(theme, "Leave"),
        help_row(theme, "esc", "close the current overlay"),
        help_row(theme, "q", "quit, and resume here next launch"),
        help_row(theme, "ctrl-c", "quit from anywhere"),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(popup("Help", theme)),
        rect,
    );
}

fn forward_modal(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let rect = centered(area, 64, 55);
    clear_popup(frame, rect);
    let block = popup("Port forward", theme);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if inner.height < 6 {
        return;
    }
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(1),
    ])
    .split(inner);
    let pod = app
        .selected_pod()
        .map(|pod| pod.key())
        .unwrap_or_else(|| "no pod selected".into());
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            pod,
            Style::default().fg(theme.cyan),
        ))),
        chunks[0],
    );
    frame.render_widget(
        field_line(theme, "Local ", &app.pf_local, app.pf_field == 0),
        chunks[1],
    );
    frame.render_widget(
        field_line(theme, "Remote", &app.pf_remote, app.pf_field == 1),
        chunks[2],
    );
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "enter start · tab field · x stop · esc close",
            Style::default().fg(theme.faint),
        ))),
        chunks[3],
    );
    let items = if app.forwards.is_empty() {
        vec![ListItem::new(Line::from(Span::styled(
            "no active forwards",
            Style::default().fg(theme.faint),
        )))]
    } else {
        app.forwards
            .iter()
            .map(|forward| {
                ListItem::new(Line::from(Span::styled(
                    format!(
                        "127.0.0.1:{} → {}/{}:{}",
                        forward.local_port, forward.namespace, forward.pod, forward.remote_port
                    ),
                    Style::default().fg(theme.peach),
                )))
            })
            .collect()
    };
    let list = List::new(items)
        .highlight_style(Style::default().bg(theme.selection))
        .highlight_symbol("▌");
    let mut state = ListState::default();
    if !app.forwards.is_empty() {
        state.select(Some(app.pf_cursor.min(app.forwards.len() - 1)));
    }
    frame.render_stateful_widget(list, chunks[4], &mut state);
}

fn debug_modal(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let rect = centered(area, 60, 50);
    clear_popup(frame, rect);
    let block = popup("Ephemeral debug", theme);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(4),
        Constraint::Length(1),
        Constraint::Min(3),
        Constraint::Length(1),
    ])
    .split(inner);
    let pod = app
        .selected_pod()
        .map(|pod| pod.key())
        .unwrap_or_else(|| "no pod".into());
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            pod,
            Style::default().fg(theme.cyan),
        ))),
        chunks[0],
    );
    let image_focus = app.debug_focus == 0;
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "Image",
            Style::default()
                .fg(if image_focus {
                    theme.accent
                } else {
                    theme.faint
                })
                .add_modifier(Modifier::BOLD),
        ))),
        chunks[1].intersection(Rect {
            height: 1,
            ..chunks[1]
        }),
    );
    let images = DEBUG_IMAGES
        .iter()
        .map(|image| ListItem::new(image.to_string()))
        .collect::<Vec<_>>();
    let mut image_state = ListState::default();
    image_state.select(Some(app.debug_image.min(DEBUG_IMAGES.len() - 1)));
    let image_area = Rect {
        x: chunks[1].x,
        y: chunks[1].y.saturating_add(1),
        width: chunks[1].width,
        height: chunks[1].height.saturating_sub(1),
    };
    frame.render_stateful_widget(
        List::new(images).highlight_style(Style::default().bg(if image_focus {
            theme.selection
        } else {
            theme.overlay
        })),
        image_area,
        &mut image_state,
    );
    let containers = app
        .selected_pod()
        .map(|pod| pod.containers.clone())
        .unwrap_or_default();
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "Target container",
            Style::default()
                .fg(if image_focus {
                    theme.faint
                } else {
                    theme.accent
                })
                .add_modifier(Modifier::BOLD),
        ))),
        chunks[2],
    );
    let container_items = if containers.is_empty() {
        vec![ListItem::new("(pod default)")]
    } else {
        containers
            .iter()
            .map(|name| ListItem::new(name.clone()))
            .collect()
    };
    let mut container_state = ListState::default();
    if !containers.is_empty() {
        container_state.select(Some(app.debug_container.min(containers.len() - 1)));
    }
    frame.render_stateful_widget(
        List::new(container_items).highlight_style(Style::default().bg(if image_focus {
            theme.overlay
        } else {
            theme.selection
        })),
        chunks[3],
        &mut container_state,
    );
    frame.render_widget(
        Paragraph::new(
            "tab switches lists · enter attaches · the container stays up so you can open a shell",
        )
        .style(Style::default().fg(theme.faint)),
        chunks[4],
    );
}

fn field_line(theme: &Theme, name: &str, value: &str, active: bool) -> Line<'static> {
    let style = if active {
        Style::default()
            .fg(theme.accent_fg)
            .bg(theme.accent)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(theme.text).bg(theme.overlay)
    };
    Line::from(vec![
        Span::styled(format!("{name}  "), Style::default().fg(theme.faint)),
        Span::styled(format!(" {value} "), style),
    ])
}

fn section(theme: &Theme, text: &str) -> Line<'static> {
    Line::from(Span::styled(
        format!(" {text}"),
        Style::default()
            .fg(theme.mauve)
            .add_modifier(Modifier::BOLD),
    ))
}

fn help_row(theme: &Theme, key: &str, label: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("  {key:<16}"), Style::default().fg(theme.cyan)),
        Span::styled(label.to_string(), Style::default().fg(theme.text)),
    ])
}

trait PickLabels {
    fn pick_namespace_label(&self) -> &str;
    fn pick_pod_label(&self) -> &str;
}

impl PickLabels for AppState {
    fn pick_namespace_label(&self) -> &str {
        self.selected_pod()
            .map(|pod| pod.namespace.as_str())
            .unwrap_or("pod")
    }
    fn pick_pod_label(&self) -> &str {
        self.selected_pod()
            .map(|pod| pod.name.as_str())
            .unwrap_or("")
    }
}

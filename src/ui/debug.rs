use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};

use crate::app::{AppState, DescribeFocus};
use crate::k8s::units::{fmt_cpu, fmt_mib};
use crate::model::format_age;

use super::theme::{Theme, status_style};
use super::widgets::panel;

pub fn render(frame: &mut Frame, area: Rect, app: &AppState, theme: &Theme) {
    let Some(detail) = app.selected_detail() else {
        frame.render_widget(
            Paragraph::new("Pod disappeared from the watch.")
                .style(Style::default().fg(theme.muted))
                .block(panel(title("describe", theme), theme, true)),
            area,
        );
        return;
    };
    let chunks =
        Layout::vertical([Constraint::Percentage(58), Constraint::Percentage(42)]).split(area);
    let spec_focus = app.describe_focus == DescribeFocus::Spec;
    let mut spec_lines = vec![
        kv(theme, "Namespace", &detail.namespace),
        kv(theme, "Name", &detail.name),
        Line::from(vec![
            label(theme, "Status"),
            Span::styled(format!("● {}", detail.status), status_style(&detail.status)),
            Span::styled(
                format!("  phase {}", detail.phase),
                Style::default().fg(theme.muted),
            ),
        ]),
        kv(theme, "Node", &detail.node),
        kv(theme, "Pod IP", &fallback(&detail.pod_ip)),
        kv(theme, "Host IP", &fallback(&detail.host_ip)),
        kv(theme, "QoS", &fallback(&detail.qos)),
        kv(theme, "Service account", &fallback(&detail.service_account)),
        kv(
            theme,
            "Age",
            &detail.created.map(format_age).unwrap_or_else(|| "-".into()),
        ),
        kv(theme, "Restarts", &detail.restarts.to_string()),
    ];
    if let Some(reason) = &detail.last_terminated {
        let exit = detail
            .last_exit_code
            .map(|code| format!("  exit {code}"))
            .unwrap_or_default();
        spec_lines.push(Line::from(Span::styled(
            format!("Last termination  {reason}{exit}"),
            Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
        )));
    }
    if !detail.conditions.is_empty() {
        spec_lines.push(section(theme, "Conditions"));
        for condition in &detail.conditions {
            let style = if condition.status == "True" && condition.type_ == "Ready" {
                Style::default().fg(Color::Green)
            } else if condition.status == "False"
                && (condition.type_ == "Ready" || condition.type_.contains("Ready"))
            {
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(theme.text)
            };
            spec_lines.push(Line::from(Span::styled(
                format!(
                    "  {}={} {}",
                    condition.type_, condition.status, condition.reason
                ),
                style,
            )));
        }
    }
    for container in &detail.containers {
        let kind = if container.init {
            "Init container"
        } else {
            "Container"
        };
        spec_lines.push(section(theme, &format!("{kind} {}", container.name)));
        spec_lines.push(kv(theme, "  Image", &container.image));
        spec_lines.push(Line::from(vec![
            label(theme, "  State"),
            Span::styled(
                container.state.clone(),
                status_style(state_word(&container.state)),
            ),
            Span::styled(
                format!(
                    "  ready {}  restarts {}",
                    container.ready, container.restarts
                ),
                Style::default().fg(theme.muted),
            ),
        ]));
        if !container.last_state.is_empty() {
            spec_lines.push(Line::from(Span::styled(
                format!("  Last  {}", container.last_state),
                Style::default().fg(Color::Red),
            )));
        }
        spec_lines.push(kv(
            theme,
            "  CPU",
            &format!(
                "req {}  lim {}",
                container.cpu_req.map(fmt_cpu).unwrap_or_else(|| "-".into()),
                container.cpu_lim.map(fmt_cpu).unwrap_or_else(|| "-".into())
            ),
        ));
        spec_lines.push(kv(
            theme,
            "  MEM",
            &format!(
                "req {}  lim {}",
                container.mem_req.map(fmt_mib).unwrap_or_else(|| "-".into()),
                container.mem_lim.map(fmt_mib).unwrap_or_else(|| "-".into())
            ),
        ));
        if !container.ports.is_empty() {
            spec_lines.push(kv(theme, "  Ports", &container.ports.join(", ")));
        }
        if !container.mounts.is_empty() {
            spec_lines.push(kv(theme, "  Mounts", &container.mounts.join(", ")));
        }
        if !container.env.is_empty() {
            spec_lines.push(Line::from(Span::styled(
                "  Env",
                Style::default().fg(theme.cyan).add_modifier(Modifier::BOLD),
            )));
            for (key, value) in &container.env {
                spec_lines.push(Line::from(Span::styled(
                    format!("    {key}={value}"),
                    Style::default().fg(theme.muted),
                )));
            }
        }
    }
    if !detail.volumes.is_empty() {
        spec_lines.push(section(theme, "Volumes"));
        spec_lines.push(Line::from(Span::styled(
            format!("  {}", detail.volumes.join(", ")),
            Style::default().fg(theme.text),
        )));
    }
    if !detail.labels.is_empty() {
        spec_lines.push(section(theme, "Labels"));
        for (key, value) in &detail.labels {
            spec_lines.push(Line::from(Span::styled(
                format!("  {key}={value}"),
                Style::default().fg(theme.muted),
            )));
        }
    }
    if !detail.annotations.is_empty() {
        spec_lines.push(section(theme, "Annotations"));
        for (key, value) in &detail.annotations {
            spec_lines.push(Line::from(Span::styled(
                format!("  {key}={value}"),
                Style::default().fg(theme.muted),
            )));
        }
    }
    frame.render_widget(
        Paragraph::new(spec_lines)
            .wrap(Wrap { trim: false })
            .scroll((app.describe_spec_scroll, 0))
            .block(panel(title("describe", theme), theme, spec_focus)),
        chunks[0],
    );

    let mut event_lines = Vec::new();
    let mut matched = app
        .events
        .iter()
        .filter(|event| {
            event.involved_name == detail.name
                && (event.involved_kind.eq_ignore_ascii_case("Pod")
                    || event.involved_kind.is_empty()
                    || event.involved_kind == "Object")
                && (event.namespace == detail.namespace || event.namespace.is_empty())
        })
        .collect::<Vec<_>>();
    matched.sort_by_key(|event| event.created);
    if matched.is_empty() {
        event_lines.push(Line::from(Span::styled(
            "No events for this pod",
            Style::default().fg(theme.faint),
        )));
    }
    for event in matched {
        let warning = event.type_.eq_ignore_ascii_case("Warning");
        let style = if warning {
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(theme.muted)
        };
        let age = event.created.map(format_age).unwrap_or_else(|| "-".into());
        event_lines.push(Line::from(Span::styled(
            format!(
                "{age:>4}  {:>7}  {:<12}  {:<18}  {}",
                event.type_, event.involved_kind, event.reason, event.message
            ),
            style,
        )));
    }
    frame.render_widget(
        Paragraph::new(event_lines)
            .wrap(Wrap { trim: false })
            .scroll((app.describe_event_scroll, 0))
            .block(panel(
                Line::from(Span::styled(
                    " events ",
                    Style::default()
                        .fg(theme.peach)
                        .add_modifier(Modifier::BOLD),
                )),
                theme,
                !spec_focus,
            )),
        chunks[1],
    );
}

fn title(text: &str, theme: &Theme) -> Line<'static> {
    Line::from(Span::styled(
        format!(" {text} "),
        Style::default()
            .fg(theme.mauve)
            .add_modifier(Modifier::BOLD),
    ))
}

fn section(theme: &Theme, text: &str) -> Line<'static> {
    Line::from(Span::styled(
        format!(" {text}"),
        Style::default()
            .fg(theme.mauve)
            .add_modifier(Modifier::BOLD),
    ))
}

fn label(theme: &Theme, name: &str) -> Span<'static> {
    Span::styled(format!("{name:<16}"), Style::default().fg(theme.faint))
}

fn kv(theme: &Theme, name: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        label(theme, name),
        Span::styled(value.to_string(), Style::default().fg(theme.text)),
    ])
}

fn fallback(value: &str) -> String {
    if value.is_empty() {
        "-".to_string()
    } else {
        value.to_string()
    }
}

fn state_word(state: &str) -> &str {
    state.split_whitespace().nth(1).unwrap_or(state)
}

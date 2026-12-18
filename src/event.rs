use std::time::Duration;

use crossterm::event::EventStream;
use futures::StreamExt;
use tokio::sync::mpsc;
use tokio::time::{MissedTickBehavior, interval};

use crate::app::AppState;
use crate::k8s::{self, ClientHandle};
use crate::model::{Command, ExecRequest, YamlRequest};
use crate::term::{self, Term};

pub async fn run(terminal: &mut Term) -> anyhow::Result<()> {
    let (commands, mut updates, clients) = k8s::spawn();
    let mut app = AppState::new();
    if let Ok((cols, rows)) = crossterm::terminal::size() {
        app.term_cols = cols;
        app.term_rows = rows;
    }
    for command in app.startup_commands() {
        dispatch(&mut app, terminal, &commands, &clients, command).await?;
    }
    let mut events = EventStream::new();
    let mut tick = interval(Duration::from_millis(33));
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);

    loop {
        terminal.draw(|frame| crate::ui::render(frame, &app))?;
        if app.quit {
            app.save_config();
            break;
        }
        tokio::select! {
            Some(msg) = updates.recv() => {
                app.on_k8s(msg);
                for _ in 0..400 {
                    match updates.try_recv() {
                        Ok(msg) => app.on_k8s(msg),
                        Err(_) => break,
                    }
                }
                for command in app.drain_commands() {
                    dispatch(&mut app, terminal, &commands, &clients, command).await?;
                }
            }
            maybe = events.next() => {
                match maybe {
                    Some(Ok(event)) => {
                        if let Some(command) = app.on_terminal(event) {
                            dispatch(&mut app, terminal, &commands, &clients, command).await?;
                        }
                        for command in app.drain_commands() {
                            dispatch(&mut app, terminal, &commands, &clients, command).await?;
                        }
                    }
                    Some(Err(err)) => app.toast_error(format!("input: {err}")),
                    None => {
                        app.save_config();
                        break;
                    }
                }
            }
            _ = tick.tick() => {
                app.on_tick();
                for command in app.drain_commands() {
                    dispatch(&mut app, terminal, &commands, &clients, command).await?;
                }
            }
        }
    }
    Ok(())
}

async fn dispatch(
    app: &mut AppState,
    terminal: &mut Term,
    commands: &mpsc::Sender<Command>,
    clients: &ClientHandle,
    command: Command,
) -> anyhow::Result<()> {
    match command {
        Command::Exec(request) if request.command.trim().is_empty() => {
            run_exec(app, terminal, clients, &request).await
        }
        Command::Yaml(request) => run_yaml(app, terminal, clients, &request).await,
        other => {
            if let Err(err) = commands.try_send(other) {
                let message = match err {
                    mpsc::error::TrySendError::Full(_) => "cluster task is busy, try again",
                    mpsc::error::TrySendError::Closed(_) => "cluster task stopped",
                };
                app.note_command_failed(message);
                app.toast_error(message);
            }
            Ok(())
        }
    }
}

async fn run_exec(
    app: &mut AppState,
    terminal: &mut Term,
    clients: &ClientHandle,
    request: &ExecRequest,
) -> anyhow::Result<()> {
    term::suspend(terminal)?;
    let _ = crossterm::terminal::enable_raw_mode();
    let client = clients.read().await.clone();
    let result = match client {
        Some(client) => k8s::debug::exec_shell(client, request).await,
        None => Err(anyhow::anyhow!("not connected to a cluster")),
    };
    let _ = crossterm::terminal::disable_raw_mode();
    term::resume(terminal)?;
    if let Err(err) = result {
        app.toast_error(format!("shell: {err}"));
    }
    Ok(())
}

async fn run_yaml(
    app: &mut AppState,
    terminal: &mut Term,
    clients: &ClientHandle,
    request: &YamlRequest,
) -> anyhow::Result<()> {
    term::suspend(terminal)?;
    let client = clients.read().await.clone();
    let result = match client {
        Some(client) => k8s::debug::inspect_yaml(client, request).await,
        None => Err(anyhow::anyhow!("not connected to a cluster")),
    };
    term::resume(terminal)?;
    match result {
        Ok(()) => app.toast_success("yaml closed"),
        Err(err) => app.toast_error(format!("yaml: {err}")),
    }
    Ok(())
}

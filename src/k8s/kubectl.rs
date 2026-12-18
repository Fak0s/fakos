use std::process::Stdio;

use anyhow::Context;
use tokio::io::AsyncReadExt;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::model::{K8sMsg, KubectlProgram, KubectlRequest};

#[derive(Debug)]
pub struct PreparedKubectl {
    pub display: String,
    pub program: KubectlProgram,
}

pub fn prepare(line: &str, context: &str, namespace: &str) -> Result<PreparedKubectl, String> {
    let rest = strip_leading_kubectl(line.trim());
    if rest.is_empty() {
        return Err("Type a kubectl command".into());
    }
    if rest.contains(['\n', '\r', '\0']) {
        return Err("kubectl line must be a single line".into());
    }
    let (args, pipe_at) = tokenize(rest)?;
    if args.is_empty() {
        return Err("Type a kubectl command".into());
    }
    let own = own_args(&args, pipe_at);
    if wants_tty(own) {
        return Err("That needs a terminal. Press e for a shell in the pod".into());
    }
    let context = if context.is_empty() || context == "in-cluster" {
        ""
    } else {
        context
    };
    if pipe_at.is_some() {
        let script = shell_script(context, namespace, rest, own);
        return Ok(PreparedKubectl {
            display: script.clone(),
            program: KubectlProgram::Shell(script),
        });
    }
    let mut full = Vec::new();
    if !context.is_empty() && !has_context(own) {
        full.push("--context".to_string());
        full.push(context.to_string());
    }
    push_namespace(&mut full, namespace, own);
    full.extend(args);
    Ok(PreparedKubectl {
        display: display_args(&full),
        program: KubectlProgram::Args(full),
    })
}

pub async fn run(
    req: KubectlRequest,
    cancel: CancellationToken,
    tx: mpsc::Sender<K8sMsg>,
) -> anyhow::Result<()> {
    let mut command = match &req.program {
        KubectlProgram::Args(args) => {
            let mut cmd = tokio::process::Command::new("kubectl");
            cmd.args(args);
            cmd
        }
        KubectlProgram::Shell(script) => {
            let mut cmd = tokio::process::Command::new("sh");
            cmd.arg("-c").arg(script);
            cmd
        }
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let mut child = command.spawn().map_err(|err: std::io::Error| {
        if err.kind() == std::io::ErrorKind::NotFound {
            anyhow::anyhow!("kubectl is not on PATH")
        } else {
            anyhow::Error::from(err).context("start kubectl")
        }
    })?;

    let mut stdout = child.stdout.take().context("kubectl stdout")?;
    let mut stderr = child.stderr.take().context("kubectl stderr")?;
    let mut out_buf = [0u8; 8192];
    let mut err_buf = [0u8; 8192];
    let mut stdout_open = true;
    let mut stderr_open = true;
    let run_id = req.run_id;
    loop {
        if !stdout_open && !stderr_open {
            break;
        }
        tokio::select! {
            _ = cancel.cancelled() => {
                let _ = child.kill().await;
                let _ = tx
                    .send(K8sMsg::CommandChunk {
                        id: run_id,
                        text: "\n(cancelled)\n".to_string(),
                    })
                    .await;
                return Ok(());
            }
            read = stdout.read(&mut out_buf), if stdout_open => {
                if !forward_read(read, &out_buf, run_id, &tx).await? {
                    stdout_open = false;
                }
            }
            read = stderr.read(&mut err_buf), if stderr_open => {
                if !forward_read(read, &err_buf, run_id, &tx).await? {
                    stderr_open = false;
                }
            }
        }
    }
    let status = child.wait().await.context("wait for kubectl")?;
    if !status.success() {
        let code = status
            .code()
            .map(|code| code.to_string())
            .unwrap_or_else(|| "signal".into());
        let _ = tx
            .send(K8sMsg::CommandChunk {
                id: run_id,
                text: format!("\nkubectl exited {code}\n"),
            })
            .await;
    }
    Ok(())
}

async fn forward_read(
    read: std::io::Result<usize>,
    buf: &[u8],
    run_id: u64,
    tx: &mpsc::Sender<K8sMsg>,
) -> anyhow::Result<bool> {
    match read {
        Ok(0) | Err(_) => Ok(false),
        Ok(n) => {
            let text = String::from_utf8_lossy(&buf[..n]).into_owned();
            if tx
                .send(K8sMsg::CommandChunk { id: run_id, text })
                .await
                .is_err()
            {
                anyhow::bail!("ui closed");
            }
            Ok(true)
        }
    }
}

fn strip_leading_kubectl(line: &str) -> &str {
    let trimmed = line.trim();
    if let Some(rest) = trimmed.strip_prefix("kubectl")
        && (rest.is_empty() || rest.starts_with(char::is_whitespace))
    {
        return rest.trim_start();
    }
    trimmed
}

fn tokenize(input: &str) -> Result<(Vec<String>, Option<usize>), String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut chars = input.chars().peekable();
    let mut quote: Option<char> = None;
    let mut pipe_at: Option<usize> = None;
    let mut token = false;
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else if ch == '\\' && q == '"' {
                if let Some(next) = chars.next() {
                    cur.push(next);
                }
            } else {
                cur.push(ch);
            }
            token = true;
            continue;
        }
        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                token = true;
            }
            '\\' => {
                if let Some(next) = chars.next() {
                    cur.push(next);
                    token = true;
                }
            }
            c if c.is_whitespace() => {
                if token {
                    args.push(std::mem::take(&mut cur));
                    token = false;
                }
            }
            '|' | '>' | '<' => {
                if token {
                    args.push(std::mem::take(&mut cur));
                    token = false;
                }
                pipe_at.get_or_insert(args.len());
            }
            ';' | '&' | '`' | '$' => {
                return Err("pipes and redirects work; other shell syntax does not".into());
            }
            _ => {
                cur.push(ch);
                token = true;
            }
        }
    }
    if quote.is_some() {
        return Err("unclosed quote".into());
    }
    if token {
        args.push(cur);
    }
    Ok((args, pipe_at))
}

fn own_args(args: &[String], pipe_at: Option<usize>) -> &[String] {
    let own = pipe_at.and_then(|end| args.get(..end)).unwrap_or(args);
    match own.iter().position(|arg| arg == "--") {
        Some(end) => own.get(..end).unwrap_or(own),
        None => own,
    }
}

fn wants_tty(args: &[String]) -> bool {
    args.iter()
        .any(|arg| arg == "-t" || arg == "-it" || arg == "-ti" || arg == "--tty")
}

fn has_context(args: &[String]) -> bool {
    args.iter()
        .any(|arg| arg == "--context" || arg.starts_with("--context="))
}

fn has_namespace(args: &[String]) -> bool {
    args.iter().any(|arg| {
        arg == "-A"
            || arg == "--all-namespaces"
            || arg == "-n"
            || arg == "--namespace"
            || arg.starts_with("--namespace=")
            || (arg.starts_with("-n") && arg.len() > 2 && !arg.starts_with("--"))
    })
}

fn push_namespace(args: &mut Vec<String>, namespace: &str, user: &[String]) {
    if has_namespace(user) || namespace.is_empty() {
        return;
    }
    if namespace == "*" {
        args.push("--all-namespaces".to_string());
        return;
    }
    args.push("-n".to_string());
    args.push(namespace.to_string());
}

fn shell_script(context: &str, namespace: &str, rest: &str, user: &[String]) -> String {
    let mut prefix = String::from("kubectl");
    if !context.is_empty() && !has_context(user) {
        prefix.push_str(" --context ");
        prefix.push_str(&shell_quote(context));
    }
    if !has_namespace(user) && !namespace.is_empty() {
        if namespace == "*" {
            prefix.push_str(" --all-namespaces");
        } else {
            prefix.push_str(" -n ");
            prefix.push_str(&shell_quote(namespace));
        }
    }
    format!("{prefix} {rest}")
}

fn display_args(args: &[String]) -> String {
    let mut parts = Vec::with_capacity(args.len() + 1);
    parts.push("kubectl".to_string());
    for arg in args {
        if arg.chars().any(char::is_whitespace) {
            parts.push(shell_quote(arg));
        } else {
            parts.push(arg.clone());
        }
    }
    parts.join(" ")
}

fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::KubectlProgram;

    #[test]
    fn adds_context_and_namespace() {
        let prepared = prepare("get pods", "prod", "payments").unwrap();
        match prepared.program {
            KubectlProgram::Args(args) => {
                assert_eq!(
                    args,
                    vec!["--context", "prod", "-n", "payments", "get", "pods"]
                );
            }
            KubectlProgram::Shell(_) => panic!("expected args"),
        }
        assert_eq!(
            prepared.display,
            "kubectl --context prod -n payments get pods"
        );
    }

    #[test]
    fn keeps_explicit_namespace_and_strips_binary() {
        let prepared = prepare("kubectl get pods -A", "prod", "payments").unwrap();
        match prepared.program {
            KubectlProgram::Args(args) => {
                assert_eq!(args, vec!["--context", "prod", "get", "pods", "-A"]);
            }
            KubectlProgram::Shell(_) => panic!("expected args"),
        }
    }

    #[test]
    fn pipe_becomes_a_shell_command() {
        let prepared = prepare("get pods | head", "prod", "default").unwrap();
        match prepared.program {
            KubectlProgram::Shell(script) => {
                assert_eq!(
                    script,
                    "kubectl --context 'prod' -n 'default' get pods | head"
                );
            }
            KubectlProgram::Args(_) => panic!("expected shell"),
        }
    }

    #[test]
    fn flags_after_a_pipe_belong_to_the_next_command() {
        for line in [
            "get pods | head -n 5",
            "get pods | grep -A 2 api",
            "get pods | sort -t / -k 2",
        ] {
            let prepared = prepare(line, "prod", "payments").unwrap();
            match prepared.program {
                KubectlProgram::Shell(script) => {
                    assert_eq!(
                        script,
                        format!("kubectl --context 'prod' -n 'payments' {line}")
                    );
                }
                KubectlProgram::Args(_) => panic!("expected shell"),
            }
        }
    }

    #[test]
    fn keeps_a_namespace_set_before_a_pipe() {
        let prepared = prepare("get pods -n kube-system | head -n 5", "prod", "payments").unwrap();
        match prepared.program {
            KubectlProgram::Shell(script) => {
                assert_eq!(
                    script,
                    "kubectl --context 'prod' get pods -n kube-system | head -n 5"
                );
            }
            KubectlProgram::Args(_) => panic!("expected shell"),
        }
    }

    #[test]
    fn flags_after_a_double_dash_belong_to_the_container() {
        let prepared =
            prepare("exec api -- tail -n 5 /var/log/app.log", "prod", "payments").unwrap();
        match prepared.program {
            KubectlProgram::Args(args) => {
                assert_eq!(
                    args,
                    vec![
                        "--context",
                        "prod",
                        "-n",
                        "payments",
                        "exec",
                        "api",
                        "--",
                        "tail",
                        "-n",
                        "5",
                        "/var/log/app.log"
                    ]
                );
            }
            KubectlProgram::Shell(_) => panic!("expected args"),
        }
        assert!(prepare("exec api -- ls -t /tmp", "prod", "payments").is_ok());
    }

    #[test]
    fn rejects_a_tty_exec() {
        let err = prepare("exec api -it -- bash", "prod", "default").unwrap_err();
        assert!(err.contains("shell"));
    }

    #[test]
    fn rejects_a_multiline_command() {
        let err = prepare("get pods\ndelete pod api", "prod", "default").unwrap_err();
        assert!(err.contains("single line"));
    }
}

---
sidebar_position: 11
---

# Debugging

## Describe

The top pane is the pod spec. The bottom pane is events for that pod. `Tab` moves between them. `j` / `k` and Page Up / Page Down scroll the focused pane. Init containers are listed with their last state, restart count, and last termination. `p` opens the previous container logs, starting with the container that last crashed. `Esc` returns to the list.

## Shell

`e` steps the TUI aside and opens a shell in the selected container. Fakos runs bash when the container has it, otherwise `sh`. Leave with `exit`, or detach with `Ctrl-]`. The TUI comes back when the session ends.

`!` asks for a command, runs it in the container, and shows the output in a panel. Fakos stays on screen. `j` and `k` scroll. Esc closes the panel and stops the command if it is still running. The last command stays in the prompt so you can run it again. A full interactive shell is `e`.

## kubectl

`:` opens a kubectl line on any tab. Type `get pods`, `describe pod name`, or a full `kubectl ...` line. Fakos runs the `kubectl` binary on your PATH and adds the on-screen context and namespace unless the line already sets them. Pipes and redirects work. Esc closes the output.

Fakos still does not write kubeconfig on its own. A kubectl line that changes config will, because that is kubectl. A command that needs a terminal, such as `exec -it`, asks you to use `e` instead.

## YAML

`Y` suspends the TUI, opens a private temp file in `$VISUAL` or `$EDITOR`, and deletes that file when the editor exits. If neither variable is set, Fakos uses `vi`. Edits in that file are not applied to the cluster. A TLS secret includes its key material in that file while the editor is open.

## Port-forward

`p` opens a form for the selected pod. The remote port defaults to the first container port, or `8080` when the pod declares none. The local port matches it, except ports below 1024, which are offered as `remote + 8000`.

| Key | Action |
| --- | --- |
| Tab | Switch between local port, remote port, and the active list |
| Digits, Backspace | Edit the focused port |
| Enter | Start `127.0.0.1:<local>` to the pod port |
| `j` `k` | Select an active forward |
| `x` | Stop the selected forward |
| Esc | Close the form. Forwards keep running |

The header shows how many forwards are open. Switching context stops them.

## Ephemeral debug

`D` on the Pods tab asks for an image and a target container. Images:

- `nicolaka/netshoot:latest`
- `busybox:1.36`
- `curlimages/curl:8.11.1`
- `alpine:3.20`

`Tab` switches lists, Enter attaches. The container is added with `sleep` so it stays up. When the toast says it started, press `e` and pick the new container to get a shell. The cluster needs permission to patch `pods/ephemeralcontainers`, and it must be able to pull the image.

# Fakos (Φακός)

A terminal UI for Kubernetes. Fakos watches the current context, switches clusters and namespaces without leaving the screen, and keeps pod metrics, describe, a shell, port-forwards, and side-by-side logs in one place.

The full documentation site lives in [`website/`](website/). After the repository is on GitHub, publish it with the Docs workflow. See [website/docs/publish.md](website/docs/publish.md).

## Requirements

- A Kubernetes cluster in the **1.33–1.37** range. This build uses the 1.37 API types.
- A kubeconfig Fakos can read, or a pod that can use the in-cluster service account.
- Permission to list pods, workloads, nodes, services, events, and namespaces. Logs, a shell in a pod, port-forward, and ephemeral containers need the matching RBAC verbs.
- Optional: [metrics-server](https://github.com/kubernetes-sigs/metrics-server). Without it, CPU and memory show `N/A (no metrics-server)` and Fakos keeps running.

Fakos reads kubeconfig the same way `kubectl` does, including the `KUBECONFIG` environment variable. The current context and its namespace are selected on startup. If no kubeconfig can be read, Fakos tries the in-cluster config and labels that context `in-cluster`.

Changing context in Fakos does not change the kubeconfig file. `~/.kube/config`, `KUBECONFIG`, and `kubectl config current-context` stay as they are. Fakos keeps the selected context in memory and in its own `config.toml`.

## Kubernetes versions

Fakos 1.0.0 is built with `kube` 5.3 and `k8s-openapi` 0.29. That client crate includes API types for Kubernetes **1.33, 1.34, 1.35, 1.36, and 1.37**. This release compiles against the **1.37** types.

| Cluster | Support |
| --- | --- |
| 1.37 | Built against this API |
| 1.33, 1.34, 1.35, 1.36 | In the API set for this client crate |
| Older than 1.33 | Outside the API versions this release is generated from |
| Newer than 1.37 | May work for unchanged APIs; not part of this build |

Core views use stable APIs: `core/v1`, `apps/v1`, `storage.k8s.io/v1`, and `certificates.k8s.io/v1`. CPU and memory need metrics-server (`metrics.k8s.io/v1beta1`). The debug container action needs `pods/ephemeralcontainers`. Cert-manager rows appear when that API is installed.

## Installation

Prebuilt binaries do not need Rust. The GitHub repository is `Fak0s/fakos`.

### Linux and macOS

```bash
curl --proto '=https' --tlsv1.2 -LsSf \
  https://github.com/Fak0s/fakos/releases/latest/download/fakos-installer.sh | sh
```

The installer writes `fakos` to `~/.local/bin`. Add that directory to `PATH` if the installer asks, then run `fakos`.

Install a specific version, or choose another directory:

```bash
curl --proto '=https' --tlsv1.2 -LsSf \
  https://github.com/Fak0s/fakos/releases/latest/download/fakos-installer.sh \
  | FAKOS_VERSION=1.0.0 FAKOS_INSTALL_DIR="$HOME/bin" sh
```

### Windows

```powershell
irm https://github.com/Fak0s/fakos/releases/latest/download/fakos-installer.ps1 | iex
```

The installer writes `fakos.exe` to `%USERPROFILE%\.local\bin`.

### Manual download

Each [GitHub Release](https://github.com/Fak0s/fakos/releases) includes archives and `SHA256SUMS`:

| System | Archive |
| --- | --- |
| Linux x86_64 | `fakos-x86_64-unknown-linux-musl.tar.gz` or `fakos-x86_64-unknown-linux-gnu.tar.gz` |
| Linux ARM64 | `fakos-aarch64-unknown-linux-musl.tar.gz` or `fakos-aarch64-unknown-linux-gnu.tar.gz` |
| macOS Apple silicon | `fakos-aarch64-apple-darwin.tar.gz` |
| macOS Intel | `fakos-x86_64-apple-darwin.tar.gz` |
| Windows x86_64 | `fakos-x86_64-pc-windows-msvc.zip` |
| Windows ARM64 | `fakos-aarch64-pc-windows-msvc.zip` |

```bash
tar -xzf fakos-x86_64-unknown-linux-musl.tar.gz
install -m 755 fakos-x86_64-unknown-linux-musl/fakos ~/.local/bin/fakos
```

### Cargo

From a clone, with Rust **1.100.1** or newer (`edition = "2024"`). `rust-toolchain.toml` selects 1.100.1.

```bash
cargo install --path .
fakos
```

From GitHub, without a local clone:

```bash
cargo install --git https://github.com/Fak0s/fakos --locked
```

Build without installing:

```bash
cargo build --release
./target/release/fakos
```

During development:

```bash
cargo run
cargo test
```

There are no command-line flags. Cluster, namespace, and theme are chosen inside the UI.

Preview the documentation site with Node.js 27 or newer:

```bash
cd website
npm install
npm start
```

## The screen

| Region | What it shows |
| --- | --- |
| Header | `FAKOS`, context, namespace, nodes ready, pods running, failed pods, port-forwards, and cluster CPU/memory versus capacity |
| Tabs | `1 Pods`, `2 Workloads`, `3 Nodes`, `4 Services`, `5 Events`, `6 Log Compare`, `7 Storage`, `8 Certs`, `9 Resources` |
| Canvas | The active list, log panes, or describe view. The focused pane uses that theme's accent. |
| Footer | Keys for the current view |
| Toast | A short confirmation or error in the corner |

`S` opens settings. Move through the themes with `j` and `k` and the screen restyles as you go. Enter or Esc keeps the one you are looking at. `T` jumps to the next theme without opening the list. The choice is saved.

Themes: Dusk, Nord, Ocean, Ember, Paper, Matrix, and Contrast. Matrix adds the falling glyph trails. Status colors stay the same in every theme: green for running, ready, and succeeded; yellow for pending, creating, and terminating; red for crash, error, failed, and OOM. Metric bars are green under 70%, yellow from 70–89%, and red at 90% and above.

To add a theme, append one `BuiltinTheme` to `THEMES` in `src/theme.rs`. Give it an `id`, a `name`, optional `aliases`, and `rain: true` if it should use the glyph trails. Settings and `T` include it automatically.

Press `?` for the in-app cheat sheet. `q` quits. `Ctrl-c` quits from anywhere.

## Navigation

These keys work on the resource lists (Pods, Workloads, Nodes, Services, Events, Storage, Certs, Resources).

| Key | Action |
| --- | --- |
| `j` `k` or arrows | Move the selection |
| `g` `G`, Home, End | Jump to the top or bottom |
| `Ctrl-d` `Ctrl-u`, Page Down, Page Up | Move half a page |
| `h` `l` or Left / Right | Previous or next tab |
| `1`–`9` or F1–F9 | Jump to a tab |
| `/` | Filter the current list. Type, Enter applies, Esc cancels |
| Mouse wheel | Scroll the current list or log pane |

The list filter is a case-insensitive substring across the visible columns (name, namespace, status, node, and similar fields).

## Contexts and namespaces

| Key | Action |
| --- | --- |
| `c` | Fuzzy context switcher |
| `n` | Fuzzy namespace switcher, with **All Namespaces** at the top |
| Type | Filter the list immediately |
| Enter | Switch and close |
| Esc | Close without switching |
| Up / Down, `Ctrl-p` / `Ctrl-n` | Move the selection. Letters are typed into the filter, so `j` and `k` do not move the list |
| `Ctrl-f` | Pin or unpin the highlighted context. Pinned contexts show a star |

Switching context or namespace cancels watches and log streams and reconnects. A context switch also stops port-forwards. A namespace switch leaves them running. All Namespaces is stored as `*` and shown as `all`.

Changing context in Fakos does not change the kubeconfig file. The switch stays inside Fakos. `kubectl` outside Fakos still uses the context already stored in kubeconfig.

## Metrics

Pods and nodes poll `metrics.k8s.io` about every 5 seconds. Each selected row shows CPU in millicores and memory in MiB, the percent of the limit (or the request when no limit is set), and a sparkline of the last 30 samples.

A missing metrics API is quiet: the header says `no metrics`, and the meters say `N/A (no metrics-server)`. Other API errors show up as a toast.

## Pods

Move to a pod, then:

| Key | Action |
| --- | --- |
| `Space` | Mark or unmark the pod for log compare (up to 4) |
| `l` | Stream logs. A multi-container pod asks which container. After a crash restart, Fakos opens the previous instance |
| `L` | Open log compare for the 2–4 marked pods |
| `d` | Describe: spec, containers, env, mounts, and related events |
| `e` | Open a shell in the pod. Multi-container pods ask which container |
| `!` | Type a command and run it in the container |
| `:` | Type a kubectl command. It uses the context and namespace on screen |
| `p` or `P` | Port-forward |
| `D` | Attach an ephemeral debug container |
| `Y` | Open the object YAML in `$EDITOR` (falls back to `vi`) |

On the other tabs, `l` moves to the next tab instead of opening logs. `Y` works for the selected workload, service, node, storage object, or certificate. Events have no YAML view.

### Storage

`7` lists persistent volume claims, persistent volumes, storage classes, attached drives, and CSI drivers together. Claims follow the namespace on screen. Volumes, classes, drives, and drivers are cluster-wide, so they stay visible in a single namespace. `Y` opens the selected object in `$EDITOR`.

### Certificates

`8` lists Kubernetes certificate signing requests, TLS secrets, and cert-manager certificates, requests, issuers, cluster issuers, orders, and challenges. Certificates, requests, issuers, orders, challenges, and TLS secrets follow the namespace on screen. Signing requests and cluster issuers stay visible in a single namespace. Cert-manager rows show up when that API is installed; a missing API stays quiet. `Y` opens the selected object in `$EDITOR`. A TLS secret includes its key material in that file.

### Resources

`9` is a split panel of every listable API in the cluster. Custom resources are marked `crd` and listed first. Built-in kinds are marked `api`. The left pane is the kind. The right pane is the objects of that kind, following the namespace on screen for namespaced kinds and showing cluster objects in every namespace. `tab` moves between the panes. Enter on a kind jumps to its objects. `Y` or Enter on an object opens it in `$EDITOR`. `C` keeps only custom resources. A kind you cannot list stays empty after one notice.

### Describe

The top pane is the pod spec. The bottom pane is events for that pod. `Tab` moves between them. `j` / `k` and Page Up / Page Down scroll the focused pane. Init containers are listed with their last state. `p` opens the previous container logs, starting with the container that last crashed. `Esc` returns to the list.

### Shell

`e` steps the TUI aside and opens a shell in the selected container. Fakos runs bash when the container has it, otherwise `sh`. Leave with `exit`, or detach with `Ctrl-]`. The TUI comes back when the session ends.

`!` asks for a command, runs it in the container, and shows the output in a panel. Fakos stays on screen. `j` and `k` scroll. Esc closes the panel and stops the command if it is still running. The last command stays in the prompt so you can run it again. A full interactive shell is `e`.

`:` opens a kubectl line on any tab. Type `get pods`, `describe pod name`, or a full `kubectl ...` line. Fakos runs the `kubectl` binary on your PATH and adds the on-screen context and namespace unless the line already sets them. Pipes and redirects work. Esc closes the output. Fakos still does not write kubeconfig on its own; a kubectl line that changes config will, because that is kubectl. A command that needs a terminal, such as `exec -it`, asks you to use `e` instead.

YAML inspection works the same way: the TUI suspends, the editor opens a private temp file, and Fakos deletes that file when the editor exits. Edits in that file are not applied to the cluster. A TLS secret includes its key material in that file while the editor is open.

### Port-forward

`p` opens a form for the selected pod. The remote port defaults to the first container port, or `8080` when the pod declares none. The local port matches it, except ports below 1024, which are offered as `remote + 8000`.

| Key | Action |
| --- | --- |
| Tab | Switch between local port, remote port, and the active list |
| Digits, Backspace | Edit the focused port |
| Enter | Start `127.0.0.1:<local>` → the pod port |
| `j` `k` | Select an active forward |
| `x` | Stop the selected forward |
| Esc | Close the form. Forwards keep running |

The header shows how many forwards are open. Switching context stops them.

### Ephemeral debug

`D` on the Pods tab asks for an image and a target container. Images:

- `nicolaka/netshoot:latest`
- `busybox:1.36`
- `curlimages/curl:8.11.1`
- `alpine:3.20`

`Tab` switches lists, Enter attaches. The container is added with `sleep` so it stays up. When the toast says it started, press `e` and pick the new container to get a shell. The cluster needs permission to patch `pods/ephemeralcontainers`, and it must be able to pull the image.

## Logs

`l` on a pod tails that container (last 400 lines, then follow). Each pane keeps at most 10,000 lines. Init containers are in the container list. If the pod is in `CrashLoopBackOff`, `Error`, or `OOMKilled` after a restart, `l` opens the previous instance, which is the run that failed. `p` switches between the current container and that previous instance.

| Key | Action |
| --- | --- |
| `f` | Follow the tail, or pause. Previous logs are a snapshot |
| `p` | Toggle logs from the previous container instance |
| `t` | Show or hide timestamps |
| `w` | Wrap lines |
| `/` | Search. The log stays on screen and matches jump as you type. Words must all match, `"quotes"` keep a phrase, `error\|fatal` is either word |
| `↑` `↓` | Next or previous match while the search bar is open |
| `1` `2` `3` `4` | Toggle error, warn, info, debug |
| `[` `]` | Previous or next container, including init containers |
| `n` `N` | Next or previous match after the search bar is closed |
| `Ctrl-r` `Ctrl-t` `Ctrl-o` | While searching: regex, match case, hide lines that do not match |
| `j` `k`, `g` `G`, Page Up / Down | Scroll. Scrolling up pauses follow |
| Esc | Back to the pod list |

Scrolling up with the wheel also pauses follow.

## Log compare

On Pods, `Space` marks two, three, or four pods, then `L` opens them side by side. Two pods split the screen in half. Three or four use a grid; `v` switches that to equal columns.

| Key | Action |
| --- | --- |
| Left / Right | Move to the pane beside this one. At the outer edge, switch tabs |
| Tab, Shift-Tab, `h` `l` | Cycle panes |
| `f` `p` `t` `w` `1`–`4` `[` `]` | Same as single-pod logs, for the focused pane |
| `/` | Search every open pane. Matches are marked in each pane, and the focused pane jumps to its hit |
| `n` `N` | Next or previous match in the focused pane. With sync on, the other panes align to that timestamp. `n` still opens namespaces when no search is active |
| `s` | Sync scroll. Moving the focused pane aligns the others by timestamp |
| `Ctrl-f` | Same as `/`: search every open pane |
| `+` | Add another pod (fuzzy picker) |
| `x` | Close the focused pane |
| `y` | Write the visible lines to `fakos-compare-YYYYMMDD-HHMMSS.log` in the current directory |
| `v` | Grid or columns |
| Esc | Return to Pods |
| `q` | Quit |

`/` searches every open pane. `Ctrl-f` does the same. The context pin is `Ctrl-f` only while the context switcher is open.

## Configuration

Theme, pinned contexts, and the last session are stored in:

| Platform | File |
| --- | --- |
| Linux | `$XDG_CONFIG_HOME/fakos/config.toml`, or `~/.config/fakos/config.toml` |
| macOS | `~/Library/Application Support/fakos/config.toml` |
| Windows | `%APPDATA%\fakos\config.toml` |

```toml
theme = "dark"       # dusk, nord, ocean, ember, paper, matrix, contrast
favorites = ["prod", "staging"]
context = "prod"
namespace = "kube-system"
view = "compare"
```

Quitting writes the open tab, list filter, cursor, Space selection, and log panes. The next launch reconnects to that context and namespace in memory and starts those log streams again. Leaving a tab with `h`, `←`, or Esc keeps the same panes running until you come back. This file is separate from `~/.kube/config`. Changing context in Fakos writes this file and does not change the kubeconfig file.

`dusk` is stored as `dark`. `green` is stored as `matrix`. `light` is stored as `paper`. `high-contrast` and `high_contrast` are stored as `contrast`. An unknown name falls back to Dusk.

Fakos does not log to the terminal. Diagnostic output is appended to `fakos.log`:

| Platform | File |
| --- | --- |
| Linux | `$XDG_DATA_HOME/fakos/fakos.log`, or `~/.local/share/fakos/fakos.log` |
| macOS | `~/Library/Application Support/fakos/fakos.log` |
| Windows | `%LOCALAPPDATA%\fakos\fakos.log` |

If that directory cannot be created, the file is written under the system temp directory instead. `RUST_LOG` controls the filter. The default is `fakos=info,kube=warn`.

## Troubleshooting

| What you see | What to check |
| --- | --- |
| `cluster: …` toast on startup | `kubectl config current-context` and `KUBECONFIG`. Fakos needs a readable kubeconfig or an in-cluster account. |
| Empty lists after a switch | RBAC for `list`/`watch` on that resource, and that the namespace exists in this context. |
| `N/A (no metrics-server)` | metrics-server is not installed, or the API returns 401, 403, 404, or 503. The rest of the UI still works. |
| The shell returns immediately | The container has no `sh` or `bash`, or the account cannot create a shell in pods. |
| Logs are empty after a crash | Press `l`, then `p` if the pane is not already showing previous logs. The failed run is the previous container instance. |
| Port-forward fails to bind | Something else is listening on `127.0.0.1:<local>`, or the port is not allowed. |
| Debug container never starts | `pods/ephemeralcontainers` permission, and whether the node can pull the image. |
| The screen is stuck after a shell or an editor | `Ctrl-c` if Fakos is still running. A panic hook restores the terminal; if it does not, run `reset`. |

Details for a failed watch, log stream, or metrics poll are in `fakos.log`.

## Security

Fakos uses the kubeconfig already on the machine. It does not write `~/.kube/config`. Context switches stay in memory.

`:` runs `kubectl` as your user. `e` and `!` run commands in a pod you can already access. Port-forwards listen on `127.0.0.1` only.

`Y` writes the selected object to a temp file that only your user can read, then deletes it after the editor exits. On a TLS secret that file contains the certificate and private key while the editor is open.

Config, logs, and exported compare files are written with owner-only permissions on Unix.

See [SECURITY.md](SECURITY.md) to report a vulnerability. Send private reports to `bako150090@yahoo.com`.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Please follow the [code of conduct](CODE_OF_CONDUCT.md).

## License

MIT. See [LICENSE](LICENSE).

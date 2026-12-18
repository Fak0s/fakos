---
sidebar_position: 2
---

# Installation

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

## Install a release binary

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

The installers check the archive against `SHA256SUMS` before they copy the binary.

## Cargo

From a clone, with Rust **1.100.1** or newer (`edition = "2024"`). Check with `rustc --version`. `rust-toolchain.toml` selects 1.100.1.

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

## Documentation site

The docs live in `website/` and use [Docusaurus](https://docusaurus.io/). Building them needs Node.js 27 or newer.

```bash
cd website
npm install
npm start
```

To publish them on GitHub Pages, see [Publish this site](./publish.md).

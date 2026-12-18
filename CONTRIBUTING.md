# Contributing

Thanks for helping with Fakos.

## Setup

You need Rust 1.100.1 or newer and a kubeconfig if you want to try the app against a cluster. `rust-toolchain.toml` selects 1.100.1. The documentation site needs Node.js 27 or newer.

```bash
cargo test
cargo build
```

`cargo test` runs the unit tests. Please do not commit `target/`, local logs, or kubeconfig files.

The documentation site is in `website/`:

```bash
cd website
npm install
npm start
```

## What to change

- Keep Kubernetes I/O in `src/k8s/`. The UI reads application state and does not call the cluster.
- Keep the render loop free of network waits. Cluster work runs in background tasks and arrives as messages.
- Cancel watches and log streams when the context or namespace changes.
- Do not `unwrap` or `expect` on cluster responses, optional Kubernetes fields, or terminal size.
- Status colors stay green, yellow, and red. Theme colors live in `src/theme.rs`.

## Pull requests

1. Keep the change focused.
2. Add or update a unit test when the behavior is logic rather than drawing.
3. Run `cargo test` and `cargo fmt` before you open the pull request. CI runs `cargo fmt`, `cargo clippy`, and `cargo test`.
4. Describe what changed and how you checked it.

## Themes

Append one theme to `THEMES` in `src/theme.rs`. Settings and `T` pick it up. Set `rain: true` only if the theme should draw the falling glyph trails.

## Releases

1. Set `version` in `Cargo.toml` to the release number.
2. Commit that change on `main`.
3. Tag the commit `v` plus the same version, for example `v1.0.0`, and push the tag.

The Release workflow builds Linux, macOS, and Windows archives, writes `SHA256SUMS`, and attaches the archives and installers to the GitHub Release. The tag must match `Cargo.toml`. A manual run of the workflow builds the archives without publishing a release.

## Reporting bugs

Open an issue with the Fakos version, your OS, the Kubernetes version if you know it, and the steps that failed. Include the relevant lines from `fakos.log` after you remove tokens, certificates, and other secrets.

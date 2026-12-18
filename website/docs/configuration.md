---
sidebar_position: 14
---

# Configuration

Theme, pinned contexts, and the last session are stored in:

| Platform | File |
| --- | --- |
| Linux | `$XDG_CONFIG_HOME/fakos/config.toml`, or `~/.config/fakos/config.toml` |
| macOS | `~/Library/Application Support/fakos/config.toml` |
| Windows | `%APPDATA%\fakos\config.toml` |

```toml
theme = "dark"
favorites = ["prod", "staging"]
context = "prod"
namespace = "kube-system"
view = "compare"
```

`theme` can be `dusk`, `nord`, `ocean`, `ember`, `paper`, `matrix`, or `contrast`. `dusk` is stored as `dark`. `green` is stored as `matrix`. `light` is stored as `paper`. `high-contrast` and `high_contrast` are stored as `contrast`. An unknown name falls back to Dusk.

Quitting writes the open tab, list filter, cursor, Space selection, and log panes. The next launch reconnects to that context and namespace in memory and starts those log streams again. Leaving a tab with `h`, `←`, or Esc keeps the same panes running until you come back. This file is separate from `~/.kube/config`. Changing context in Fakos writes this file and does not change the kubeconfig file.

## Diagnostic log

Fakos does not log to the terminal. Diagnostic output is appended to `fakos.log`:

| Platform | File |
| --- | --- |
| Linux | `$XDG_DATA_HOME/fakos/fakos.log`, or `~/.local/share/fakos/fakos.log` |
| macOS | `~/Library/Application Support/fakos/fakos.log` |
| Windows | `%LOCALAPPDATA%\fakos\fakos.log` |

If that directory cannot be created, the file is written under the system temp directory instead. `RUST_LOG` controls the filter. The default is `fakos=info,kube=warn`.

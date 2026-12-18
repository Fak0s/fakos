---
sidebar_position: 3
---

# The screen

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

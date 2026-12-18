---
sidebar_position: 13
---

# Log compare

On Pods, `Space` marks two, three, or four pods, then `L` opens them side by side. Two pods split the screen in half. Three or four use a grid. `v` switches that to equal columns.

| Key | Action |
| --- | --- |
| Left / Right | Move to the pane beside this one. At the outer edge, switch tabs |
| Tab, Shift-Tab, `h` `l` | Cycle panes |
| `f` `p` `t` `w` `1`–`4` `[` `]` | Same as single-pod logs, for the focused pane |
| `/` | Search every open pane. Matches are marked in each pane, and the focused pane jumps to its hit |
| `n` `N` | Next or previous match in the focused pane. With sync on, the other panes align to that timestamp. `n` still opens namespaces when no search is active |
| `s` | Sync scroll. Moving the focused pane aligns the others by timestamp |
| `Ctrl-f` | Same as `/`: search every open pane |
| `+` | Add another pod with the fuzzy picker |
| `x` | Close the focused pane |
| `y` | Write the visible lines to `fakos-compare-YYYYMMDD-HHMMSS.log` in the current directory |
| `v` | Grid or columns |
| Esc | Return to Pods |
| `q` | Quit |

`/` searches every open pane. The search bar shows how many matches are in the focused pane and across all panes. `Ctrl-f` does the same search. The context pin is `Ctrl-f` only while the context switcher is open.

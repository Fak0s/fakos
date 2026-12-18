---
sidebar_position: 12
---

# Logs

`l` on a pod tails that container. Fakos loads the last 400 lines, then follows. Each pane keeps at most 10,000 lines. Init containers are in the container list.

If the pod is in `CrashLoopBackOff`, `Error`, or `OOMKilled` after a restart, `l` opens the previous instance. That is the run that failed. The current instance is often still waiting, so its logs are empty. Press `p` to switch between the current container and the previous instance.

| Key | Action |
| --- | --- |
| `f` | Follow the tail, or pause. Previous logs are a snapshot |
| `p` | Toggle logs from the previous container instance |
| `t` | Show or hide timestamps |
| `w` | Wrap lines |
| `/` | Search. The log stays on screen and matches jump as you type |
| `↑` `↓` | Next or previous match while the search bar is open |
| `1` `2` `3` `4` | Toggle error, warn, info, debug |
| `[` `]` | Previous or next container, including init containers |
| `n` `N` | Next or previous match after the search bar is closed |
| `Ctrl-r` `Ctrl-t` `Ctrl-o` | While searching: regex, match case, hide lines that do not match |
| `j` `k`, `g` `G`, Page Up / Down | Scroll. Scrolling up pauses follow |
| Esc | Back to the pod list |

Scrolling up with the wheel also pauses follow.

## Search

Press `/` and type. Matches are highlighted and the view jumps as you type.

- Words must all match: `timeout payment`
- Quotes keep a phrase: `"connection refused"`
- A pipe matches either word: `error|fatal`
- `Ctrl-r` treats the query as a regular expression
- `Ctrl-t` matches case
- `Ctrl-o` hides lines that do not match

The search bar shows the match count. `Enter` keeps the search. `Esc` restores the previous view. A bad regular expression or an unclosed quote shows the error and matches nothing.

To compare several pods at once, see [log compare](./log-compare.md).

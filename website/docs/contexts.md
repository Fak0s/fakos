---
sidebar_position: 5
---

# Contexts and namespaces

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

Changing context in Fakos does not change the kubeconfig file. `~/.kube/config`, `KUBECONFIG`, and `kubectl config current-context` stay as they are. The switch stays inside Fakos. `kubectl` outside Fakos still uses the context already stored in kubeconfig.

A `:` kubectl line that itself changes kubeconfig will change that file, because that command is kubectl.

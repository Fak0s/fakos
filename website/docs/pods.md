---
sidebar_position: 7
---

# Pods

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

See [debugging](./debugging.md) for the shell, kubectl, port-forward, and YAML details.

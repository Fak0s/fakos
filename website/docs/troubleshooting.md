---
sidebar_position: 15
---

# Troubleshooting

| What you see | What to check |
| --- | --- |
| `cluster: …` toast on startup | `kubectl config current-context` and `KUBECONFIG`. Fakos needs a readable kubeconfig or an in-cluster account. |
| Lists fail on an old cluster | This release is generated from Kubernetes 1.33–1.37 APIs. See [installation](./installation.md). |
| Empty lists after a switch | RBAC for `list`/`watch` on that resource, and that the namespace exists in this context. |
| `N/A (no metrics-server)` | metrics-server is not installed, or the API returns 401, 403, 404, or 503. The rest of the UI still works. |
| The shell returns immediately | The container has no `sh` or `bash`, or the account cannot create a shell in pods. |
| Logs are empty after a crash | Press `l`, then `p` if the pane is not already showing previous logs. The failed run is the previous container instance. |
| Port-forward fails to bind | Something else is listening on `127.0.0.1:<local>`, or the port is not allowed. |
| Debug container never starts | `pods/ephemeralcontainers` permission, and whether the node can pull the image. |
| The screen is stuck after a shell or an editor | `Ctrl-c` if Fakos is still running. A panic hook restores the terminal. If it does not, run `reset`. |

Details for a failed watch, log stream, or metrics poll are in `fakos.log`. See [configuration](./configuration.md) for the log path.

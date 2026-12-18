---
sidebar_position: 16
---

# Security

Fakos uses the kubeconfig already on the machine. It does not write `~/.kube/config`. Context switches stay in memory.

`:` runs `kubectl` as your user. `e` and `!` run commands in a pod you can already access. Port-forwards listen on `127.0.0.1` only.

`Y` writes the selected object to a temp file that only your user can read, then deletes it after the editor exits. On a TLS secret that file contains the certificate and private key while the editor is open.

Config, logs, and exported compare files are written with owner-only permissions on Unix.

Report a vulnerability privately to `bako150090@yahoo.com`. Do not open a public issue for a security problem. The full policy is in `SECURITY.md` in the repository.

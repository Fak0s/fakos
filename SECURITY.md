# Security

## Reporting a vulnerability

Please report security issues privately to `bako150090@yahoo.com`. Do not open a public issue for a vulnerability.

Include the Fakos version, the affected command or screen, and the steps to reproduce it. Leave out kubeconfig contents, tokens, certificates, and private keys.

## What Fakos does with cluster access

Fakos reads kubeconfig the same way `kubectl` does, including `KUBECONFIG`. It can also use the in-cluster service account. It does not write kubeconfig. A context switch stays in the running process.

The account you use is the account Fakos uses. List, watch, logs, exec, port-forward, and ephemeral containers all need the matching RBAC permissions.

## Local commands

`:` runs the `kubectl` binary on your `PATH` with the context and namespace on screen, unless the line already sets them. Pipes and redirects are passed to the local shell. Fakos rejects `;`, `&`, backticks, `$`, and multiline input. A kubectl line that changes kubeconfig will change it, because that is kubectl.

`e` opens a shell in the selected container. `!` runs one command in that container with `sh -c`. Both use your cluster credentials.

`Y` fetches the selected object and opens it in `$VISUAL` or `$EDITOR`, or `vi` if neither is set. The temp file is created for your user only and deleted when the editor exits. A TLS secret includes certificate and key material in that file while it is open. Edits are not applied to the cluster.

## Local files

On Unix, Fakos creates its config directory, log file, YAML temp file, and exported compare logs so that only the owner can read them.

Port-forwards bind `127.0.0.1` only.

## Dependencies

Fakos talks to the cluster with kube-rs over TLS. Keep dependencies updated, and rebuild after a security release of kube, rustls, or the Rust toolchain.
# Changelog

## 1.0.0

First stable public version.

- Watch pods, workloads, nodes, services, events, storage, certificates, and every listable API, including custom resources.
- Switch context and namespace without writing kubeconfig.
- Stream one pod's logs, or compare two to four pods side by side.
- Search logs with words, phrases, `a|b`, optional regex, and match jumping. In compare, `/` searches every open pane.
- Show CPU and memory when metrics-server is installed.
- Describe a pod, open a shell, run a command in a container, run kubectl, port-forward, attach an ephemeral debug container, and inspect YAML.
- Save theme, pins, and the last session.
- Build with Rust 1.100.1 and current crate releases, including kube 5.3, ratatui 0.30, and k8s-openapi 0.29. YAML uses `yaml_serde`.
- Document Kubernetes 1.33–1.37 as the supported cluster range for this release.
- Add CI for format, clippy, tests, and the documentation build.
- Publish GitHub Release binaries for Linux, macOS, and Windows, with curl and PowerShell installers.
- Open previous container logs after a crash restart, including init containers, and switch with `p`.

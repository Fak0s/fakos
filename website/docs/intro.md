---
sidebar_position: 1
slug: /intro
---

# Fakos

Fakos is a terminal UI for Kubernetes. It watches the current context, switches clusters and namespaces without leaving the screen, and keeps pod metrics, describe, a shell, port-forwards, and side-by-side logs in one place.

This release supports Kubernetes **1.33 through 1.37**. See [installation](./installation.md) for the version table and for curl, PowerShell, and Cargo install steps.

## What you can do

- Watch pods, workloads, nodes, services, events, storage, certificates, and every listable API, including custom resources.
- Switch context and namespace in memory. Changing context in Fakos does not change the kubeconfig file.
- Stream one pod, or compare two to four pods side by side.
- Search logs with words, phrases, `a|b`, optional regex, and match jumping.
- Show CPU and memory when metrics-server is installed.
- Describe a pod, open a shell, run a command in a container, run kubectl, port-forward, attach an ephemeral debug container, and inspect YAML.

## Next

Start with [installation](./installation.md), then read [the screen](./screen.md) and [logs](./logs.md).

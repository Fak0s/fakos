---
sidebar_position: 6
---

# Metrics

Pods and nodes poll `metrics.k8s.io` about every 5 seconds. Each selected row shows CPU in millicores and memory in MiB, the percent of the limit (or the request when no limit is set), and a sparkline of the last 30 samples.

A missing metrics API is quiet: the header says `no metrics`, and the meters say `N/A (no metrics-server)`. Other API errors show up as a toast.

Metric bars are green under 70%, yellow from 70–89%, and red at 90% and above.

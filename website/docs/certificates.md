---
sidebar_position: 9
---

# Certificates

`8` lists Kubernetes certificate signing requests, TLS secrets, and cert-manager certificates, requests, issuers, cluster issuers, orders, and challenges.

Certificates, requests, issuers, orders, challenges, and TLS secrets follow the namespace on screen. Signing requests and cluster issuers stay visible in a single namespace.

Cert-manager rows show up when that API is installed. A missing API stays quiet.

`Y` opens the selected object in `$EDITOR`. A TLS secret includes its key material in that file while the editor is open. Fakos deletes the file when the editor exits.

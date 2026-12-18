---
sidebar_position: 18
---

# Publish this site

The documentation site is a [Docusaurus](https://docusaurus.io/) app in `website/`. GitHub Pages can host it.

## Preview locally

```bash
cd website
npm install
npm start
```

Build the static site:

```bash
cd website
npm run build
npm run serve
```

## GitHub Pages

1. Push this repository to GitHub as `Fak0s/fakos`.
2. Open **Settings → Pages**.
3. Set **Source** to **GitHub Actions**.
4. Push to `main` or `master`, or run the **Docs** workflow by hand.

The workflow in `.github/workflows/docs.yml` builds `website/` and deploys it. It sets the site URL from the repository owner and name. For `Fak0s/fakos` the site is `https://fak0s.github.io/fakos/`.

The first deploy can take a minute after the workflow finishes.

## GitHub Releases

Push a `v*` tag that matches `Cargo.toml`. The Release workflow in `.github/workflows/release.yml` builds the binaries and publishes them on the repository Releases page. Install instructions are in [Installation](./installation.md).

## Custom domain

Put a `CNAME` file in `website/static/` with the domain name. Then set these environment variables in the workflow if the default GitHub Pages URL is no longer correct:

- `DOCUSAURUS_URL`
- `DOCUSAURUS_BASE_URL`

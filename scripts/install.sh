#!/bin/sh
set -eu

REPO="${FAKOS_REPO:-Fak0s/fakos}"
VERSION="${FAKOS_VERSION:-latest}"
INSTALL_DIR="${FAKOS_INSTALL_DIR:-$HOME/.local/bin}"

if [ -z "$REPO" ]; then
  echo "Set FAKOS_REPO to Fak0s/fakos, or run the installer from a GitHub Release." >&2
  exit 1
fi

need() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "This installer needs $1." >&2
    exit 1
  fi
}

need curl
need tar
need uname
need mktemp

os=$(uname -s)
arch=$(uname -m)

case "$arch" in
  x86_64 | amd64) arch="x86_64" ;;
  aarch64 | arm64) arch="aarch64" ;;
  *)
    echo "Unsupported CPU architecture: $arch" >&2
    exit 1
    ;;
esac

case "$os" in
  Linux)
    if [ "$arch" = "x86_64" ] || [ "$arch" = "aarch64" ]; then
      targets="${arch}-unknown-linux-musl ${arch}-unknown-linux-gnu"
    else
      echo "Unsupported Linux architecture: $arch" >&2
      exit 1
    fi
    ;;
  Darwin)
    targets="${arch}-apple-darwin"
    ;;
  *)
    echo "Unsupported operating system: $os. On Windows, use install.ps1." >&2
    exit 1
    ;;
esac

if [ "$VERSION" = "latest" ]; then
  base="https://github.com/${REPO}/releases/latest/download"
else
  case "$VERSION" in
    v*) tag="$VERSION" ;;
    *) tag="v${VERSION}" ;;
  esac
  base="https://github.com/${REPO}/releases/download/${tag}"
fi

tmpdir=$(mktemp -d)
trap 'rm -rf "$tmpdir"' EXIT INT TERM

download() {
  curl --proto '=https' --tlsv1.2 -fsSL "$1" -o "$2"
}

if ! download "${base}/SHA256SUMS" "${tmpdir}/SHA256SUMS"; then
  echo "Could not download SHA256SUMS from ${base}." >&2
  exit 1
fi

archive=""
target=""
for candidate in $targets; do
  name="fakos-${candidate}.tar.gz"
  if download "${base}/${name}" "${tmpdir}/${name}"; then
    archive="$name"
    target="$candidate"
    break
  fi
done

if [ -z "$archive" ]; then
  echo "No release archive matched this machine (${os} ${arch})." >&2
  exit 1
fi

expected=$(awk -v file="$archive" '$2 == file { print $1; exit }' "${tmpdir}/SHA256SUMS")
if [ -z "$expected" ]; then
  echo "SHA256SUMS has no entry for ${archive}." >&2
  exit 1
fi

if command -v sha256sum >/dev/null 2>&1; then
  actual=$(sha256sum "${tmpdir}/${archive}" | awk '{ print $1 }')
elif command -v shasum >/dev/null 2>&1; then
  actual=$(shasum -a 256 "${tmpdir}/${archive}" | awk '{ print $1 }')
else
  echo "This installer needs sha256sum or shasum to verify the download." >&2
  exit 1
fi

if [ "$actual" != "$expected" ]; then
  echo "Checksum mismatch for ${archive}." >&2
  exit 1
fi

tar -C "$tmpdir" -xzf "${tmpdir}/${archive}"
binary="${tmpdir}/fakos-${target}/fakos"
if [ ! -f "$binary" ]; then
  echo "The archive did not contain fakos." >&2
  exit 1
fi

mkdir -p "$INSTALL_DIR"
cp "$binary" "${INSTALL_DIR}/fakos"
chmod 755 "${INSTALL_DIR}/fakos"

echo "Installed fakos to ${INSTALL_DIR}/fakos"
case ":$PATH:" in
  *":${INSTALL_DIR}:"*) ;;
  *)
    echo "Add ${INSTALL_DIR} to PATH, then run: fakos"
    ;;
esac

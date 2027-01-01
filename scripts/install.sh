#!/usr/bin/env bash
set -euo pipefail

REPO="badwoozie/lstat"
BIN="lstat"
INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"

need() { command -v "$1" >/dev/null 2>&1; }

if [ "$(uname -s)" != "Linux" ]; then
  echo "This installer currently supports Linux only." >&2
  echo "For Windows, use the PowerShell installer from README." >&2
  exit 1
fi

arch="$(uname -m)"
case "$arch" in
  x86_64|amd64) asset="lstat-linux-x86_64.tar.gz" ;;
  aarch64|arm64) asset="lstat-linux-aarch64.tar.gz" ;;
  *)
    echo "Unsupported architecture: $arch" >&2
    echo "Install from source: cargo install --path ." >&2
    exit 1
    ;;
esac

tmp="$(mktemp -d)"
cleanup() { rm -rf "$tmp"; }
trap cleanup EXIT

url="https://github.com/${REPO}/releases/latest/download/${asset}"
echo "Downloading $url"
if need curl; then
  curl -fL "$url" -o "$tmp/pkg.tar.gz"
elif need wget; then
  wget -O "$tmp/pkg.tar.gz" "$url"
else
  echo "curl or wget is required." >&2
  exit 1
fi

tar -xzf "$tmp/pkg.tar.gz" -C "$tmp"
bin_path="$(find "$tmp" -type f -name "$BIN" | head -n1)"
if [ -z "$bin_path" ]; then
  echo "Binary not found in archive." >&2
  exit 1
fi

chmod +x "$bin_path"
mkdir -p "$INSTALL_DIR" 2>/dev/null || true
if [ -w "$INSTALL_DIR" ]; then
  install -m 0755 "$bin_path" "$INSTALL_DIR/$BIN"
else
  sudo install -m 0755 "$bin_path" "$INSTALL_DIR/$BIN"
fi

echo "Installed: $INSTALL_DIR/$BIN"
"$INSTALL_DIR/$BIN" --version || true
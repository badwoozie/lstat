#!/usr/bin/env bash
set -euo pipefail

REPO="badwoozie/lstat"
BIN="lstat"
INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"

need() { command -v "$1" >/dev/null 2>&1; }

if [ "$(uname -s)" != "Linux" ]; then
  echo "This installer currently supports Linux only." >&2
  echo "For Windows, run: irm https://raw.githubusercontent.com/badwoozie/lstat/main/scripts/install.ps1 | iex" >&2
  exit 1
fi

arch="$(uname -m)"
case "$arch" in
  x86_64|amd64) asset="lstat-linux-x86_64.tar.gz" ;;
  *) echo "Unsupported architecture: $arch (prebuilt asset available for x86_64; build from source for $arch)" >&2; exit 1 ;;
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

if mkdir -p "$INSTALL_DIR" 2>/dev/null && [ -w "$INSTALL_DIR" ]; then
  install -m 0755 "$bin_path" "$INSTALL_DIR/$BIN"
else
  echo "Installing to $INSTALL_DIR (requires sudo)..."
  sudo mkdir -p "$INSTALL_DIR"
  sudo install -m 0755 "$bin_path" "$INSTALL_DIR/$BIN"
fi

echo "Installed: $INSTALL_DIR/$BIN"
"$INSTALL_DIR/$BIN" --version
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) echo "Note: $INSTALL_DIR is not in your PATH. Add it or run $INSTALL_DIR/$BIN directly." ;;
esac

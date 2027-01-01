#!/usr/bin/env bash
set -euo pipefail
REPO="badwoozie/lstat"
ARCH="$(dpkg --print-architecture 2>/dev/null || uname -m)"
case "$ARCH" in
  amd64|x86_64) pattern="amd64.deb" ;;
  arm64|aarch64) pattern="arm64.deb" ;;
  *) echo "Unsupported arch: $ARCH" >&2; exit 1 ;;
esac

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
api="https://api.github.com/repos/${REPO}/releases/latest"
echo "Finding latest .deb release..."
url=$(curl -fsSL "$api" | grep -oE "https://[^\"]*${pattern}" | head -n1)
if [ -z "$url" ]; then
  echo "No .deb asset found for $pattern" >&2
  echo "See: https://github.com/${REPO}/releases" >&2
  exit 1
fi
echo "Downloading $url"
curl -fL "$url" -o "$tmp/lstat.deb"
echo "Installing (sudo apt install)..."
sudo apt install -y "$tmp/lstat.deb"
echo "Installed. Run: lstat"

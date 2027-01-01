#!/usr/bin/env bash
set -euo pipefail
REPO="badwoozie/lstat"
ARCH="$(dpkg --print-architecture 2>/dev/null || uname -m)"
case "$ARCH" in
  amd64|x86_64) pattern='amd64\.deb' ;;
  *) echo "Unsupported architecture for prebuilt .deb: $ARCH (amd64 only; build from source for others)" >&2; exit 1 ;;
esac

if ! command -v curl >/dev/null 2>&1; then
  echo "curl is required." >&2
  exit 1
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
api="https://api.github.com/repos/${REPO}/releases/latest"
echo "Finding latest .deb release..."
url=$(curl -fsSL "$api" | grep -oE "\"browser_download_url\":[[:space:]]*\"https://[^\"]*${pattern}\"" | head -n1 | sed -E 's/.*"([^"]+)"$/\1/')
if [ -z "$url" ]; then
  echo "No .deb asset found for $ARCH" >&2
  echo "See: https://github.com/${REPO}/releases" >&2
  exit 1
fi
echo "Downloading $url"
curl -fL "$url" -o "$tmp/lstat.deb"
echo "Installing with sudo apt install..."
sudo apt install -y "$tmp/lstat.deb"
echo "Installed. Run: lstat"

#!/bin/sh
# Install the dram program from a GitHub release into ~/.local/bin.
#   DRAM_VERSION=v1.2 ./install.sh    install that release (default: the latest)
#   DRAM_BIN_DIR=/some/dir ./install.sh
set -eu
repo=https://github.com/SmoothHLiam/dram
dir="${DRAM_BIN_DIR:-$HOME/.local/bin}"
case "$(uname -s)-$(uname -m)" in
  Darwin-*) asset=dram-macos-universal.tar.gz ;;
  Linux-x86_64) asset=dram-linux-x86_64.tar.gz ;;
  *)
    echo "There is no prebuilt dram for $(uname -s) $(uname -m). Build it with Rust instead:" >&2
    echo "  cargo install --git $repo dram-desktop" >&2
    exit 1 ;;
esac
if [ -n "${DRAM_VERSION:-}" ]; then base="$repo/releases/download/$DRAM_VERSION"; else base="$repo/releases/latest/download"; fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL "$base/$asset" -o "$tmp/$asset"
curl -fsSL "$base/SHA256SUMS" -o "$tmp/SHA256SUMS"
# shortcut: the checksum comes from the same release, so it catches a broken download, not a
# tampered release; pin expected hashes here if that ever matters
want=$(awk -v f="$asset" '$2 == f { print $1 }' "$tmp/SHA256SUMS")
if command -v sha256sum >/dev/null 2>&1; then got=$(sha256sum "$tmp/$asset"); else got=$(shasum -a 256 "$tmp/$asset"); fi
got=${got%% *}
if [ -z "$want" ] || [ "$want" != "$got" ]; then
  echo "checksum mismatch for $asset: expected '$want', got '$got'" >&2
  exit 1
fi
tar -xzf "$tmp/$asset" -C "$tmp"
mkdir -p "$dir"
cp "$tmp/dram/dram" "$dir/dram"
chmod +x "$dir/dram"
echo "installed $dir/dram"
case ":$PATH:" in
  *":$dir:"*) ;;
  *) echo "$dir is not on your PATH. Run it as $dir/dram, or add that folder to PATH." ;;
esac

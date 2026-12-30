#!/bin/bash
# Installs or updates strumline, compose and the glow-scenes agent skill on a Mac.
#   curl -fsSL https://raw.githubusercontent.com/whyisitworking/strumline/main/install.sh | bash
# From a copy of the repository, ./install.sh installs that copy.
set -euo pipefail

REPO=https://github.com/whyisitworking/strumline.git
CACHE="$HOME/.cache/strumline"          # the download, kept so that updates build quickly
BIN="$HOME/.local/bin"
SKILL="$HOME/.claude/skills/glow-scenes"

say() { printf '\n==> %s\n' "$*"; }
stop() { printf '\n%s\n' "$*" >&2; exit 1; }

# Everything is in a function, so a download that breaks off runs nothing.
main() {
  [ "$(uname)" = Darwin ] || stop "This installer is for macOS."
  xcode-select -p >/dev/null 2>&1 || stop "Apple's command line tools are missing. Run: xcode-select --install
When that has finished, run this installer again."

  # Tools may be installed but not on the PATH.
  users_path="$PATH"
  export PATH="$PATH:$BIN:${CARGO_HOME:-$HOME/.cargo}/bin:/opt/homebrew/bin:/usr/local/bin"

  # The scenes run on MLX, which needs Apple silicon.
  scenes=true
  [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ] || scenes=false

  missing=()
  command -v cargo >/dev/null || missing+=(rust)
  command -v ffmpeg >/dev/null || missing+=(ffmpeg)
  if $scenes; then command -v uv >/dev/null || missing+=(uv); fi
  if [ ${#missing[@]} -gt 0 ]; then
    command -v brew >/dev/null || stop "Homebrew is needed to install: ${missing[*]}
Install it from https://brew.sh, then run this installer again."
    say "Installing ${missing[*]} with Homebrew"
    brew install "${missing[@]}" </dev/null
  fi

  here="$(cd "$(dirname "${BASH_SOURCE[0]:-/}")" && pwd)"
  if [ ! -f "$here/strumline/Cargo.toml" ]; then
    say "Downloading"
    here="$CACHE"
    if [ -d "$CACHE/.git" ]; then
      git -C "$CACHE" fetch --quiet --depth 1 "$REPO" HEAD
      git -C "$CACHE" reset --quiet --hard FETCH_HEAD
    else
      mkdir -p "$(dirname "$CACHE")"
      git clone --quiet --depth 1 "$REPO" "$CACHE"
    fi
  fi

  say "Building strumline (the first time takes a few minutes)"
  cargo install --quiet --path "$here/strumline" --locked --force --root "$HOME/.local" </dev/null ||
    stop "The build failed. If it says that Rust is too old, run: rustup update (or: brew upgrade rust)"
  "$BIN/strumline" --help >/dev/null

  if $scenes; then install_scenes; else
    say "Skipped the scenes: compose needs a Mac with Apple silicon"
  fi
  add_to_path

  say "Ready. Try: strumline song.mp3 --visual curl --preview"
  echo "    To update later: strumline update"
}

install_scenes() {
  say "Installing compose and the glow-scenes skill"
  if [ -L "$SKILL" ]; then
    echo "$SKILL is a link, so it was left alone."
  else
    # Scenes the user added stay. Files that are replaced are kept in a backup folder.
    backup="$HOME/.cache/strumline-replaced/$(date +%Y-%m-%d-%H%M%S)"
    mkdir -p "$SKILL"
    rsync -a --checksum --backup --backup-dir="$backup" --exclude __pycache__ --exclude .DS_Store \
      "$here/skills/glow-scenes/" "$SKILL/"
    if [ -d "$backup" ]; then echo "Earlier versions of changed files: $backup"; fi
  fi
  if [ -e "$BIN/compose" ] && [[ "$(readlink "$BIN/compose" || true)" != */glow-scenes/scripts/compose.py ]]; then
    echo "$BIN/compose is another program, so it was left alone. Run $SKILL/scripts/compose.py instead."
  else
    ln -sf "$SKILL/scripts/compose.py" "$BIN/compose"
  fi
  "$SKILL/scripts/compose.py" --scenes </dev/null    # also downloads its Python parts
}

add_to_path() {
  case ":$users_path:" in *":$BIN:"*) return ;; esac
  case "${SHELL:-}" in
    */zsh) profile="$HOME/.zshrc" ;;
    */bash) profile="$HOME/.bash_profile" ;;
    *) say "Add $BIN to your PATH to use the commands by name"; return ;;
  esac
  # shellcheck disable=SC2016  # the profile expands it, not this script
  line='export PATH="$HOME/.local/bin:$PATH"'
  grep -qsF "$line" "$profile" || printf '\n%s\n' "$line" >> "$profile"
  say "Added $BIN to your PATH in $profile. Open a new terminal to use the commands."
}

main "$@"
exit

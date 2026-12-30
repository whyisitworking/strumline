#!/bin/bash
# Installs or updates strumline and its skill for coding agents on a Mac.
#   curl -fsSL https://raw.githubusercontent.com/whyisitworking/strumline/main/install.sh | bash
# From a copy of the repository, ./install.sh installs that copy.
set -euo pipefail

REPO=https://github.com/whyisitworking/strumline.git
CACHE="$HOME/.cache/strumline"          # the download, kept so that updates build quickly
BIN="$HOME/.local/bin"
SKILL="$HOME/.agents/skills/strumline"     # where Codex and other agents look
CLAUDE="$HOME/.claude/skills"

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

  missing=()
  command -v cargo >/dev/null || missing+=(rust)
  command -v ffmpeg >/dev/null || missing+=(ffmpeg)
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

  install_skill
  remove_compose
  add_to_path

  say "Ready. Try: strumline song.mp3 visual=ring scene=lake --preview"
  echo "    To update later: strumline update"
}

install_skill() {
  say "Installing the strumline skill for coding agents"
  # Whatever is replaced is kept in a backup folder.
  backup="$HOME/.cache/strumline-replaced/$(date +%Y-%m-%d-%H%M%S)"
  # The skill had another name before.
  put_away "$CLAUDE/glow-scenes"
  if [ -L "$SKILL" ]; then
    echo "$SKILL is a link, so it was left alone."
  else
    mkdir -p "$SKILL"
    rsync -a --checksum --backup --backup-dir="$backup" --exclude .DS_Store "$here/skills/strumline/" "$SKILL/"
  fi
  # Claude Code has a folder of its own.
  mkdir -p "$CLAUDE"
  put_away "$CLAUDE/strumline"
  [ -L "$CLAUDE/strumline" ] || ln -s "$SKILL" "$CLAUDE/strumline"
  if [ -d "$backup" ]; then echo "Earlier files: $backup"; fi
}

# Moves a folder to the backup. Links are left alone.
put_away() {
  if [ -d "$1" ] && [ ! -L "$1" ]; then
    mkdir -p "$backup"
    mv "$1" "$backup/"
  fi
}

# The command that drew the scenes before strumline did. Only version 0.1.0 had it, and the skill called glow-scenes.
# Once nobody updates from 0.1.0 any more, this function and the glow-scenes line above can go.
remove_compose() {
  if [ -L "$BIN/compose" ] && [[ "$(readlink "$BIN/compose")" == */glow-scenes/scripts/compose.py ]]; then
    rm "$BIN/compose"
    echo "Removed compose: strumline draws the scenes now, with scene=lake"
  fi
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

#!/bin/sh
# Installs WordPerch for you on this Linux computer, without administrator rights:
#
#   curl -fsSL https://github.com/StevenBuglione/wordperch/releases/download/downloads/install.sh | sh
#
# It downloads one program, compares its checksum with the one written here and starts `wordperch setup`. That program
# checks the signature of everything it installs. Options after `sh -s --` go to setup. WORDPERCH_RELEASES names another
# address, for a mirror. tools/release/release fills in the checksums. docs/v2.0/platform/server-manager.md explains it.
set -eu

fail() {
  echo "WordPerch wasn't installed: $1" >&2
  exit 1
}

fetch() {
  case $1 in
    http://127.0.0.1:*) set -- "$1" "$2" http ;;
    *) set -- "$1" "$2" https ;;
  esac
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --proto "=$3" -A '' -o "$2" "$1"
  elif command -v wget >/dev/null 2>&1; then
    wget -q -U '' -O "$2" "$1"
  else
    fail "this computer has neither curl nor wget."
  fi
}

main() {
  releases=${WORDPERCH_RELEASES:-}
  from=${releases:-@RELEASES@}
  case $from in
    https://* | http://127.0.0.1:*) ;;
    *) fail "its address has to begin with https://." ;;
  esac
  [ "$(uname -s)" = Linux ] || fail "it runs on Linux."
  case $(uname -m) in
    x86_64 | amd64) processor=x86_64 sum=@SUM_x86_64@ ;;
    aarch64 | arm64) processor=aarch64 sum=@SUM_aarch64@ ;;
    *) fail "there is no version for this processor, $(uname -m)." ;;
  esac
  [ "$(id -u)" != 0 ] || fail "run this as the person whose server it is, without sudo."
  folder=$(mktemp -d)
  trap 'rm -rf "$folder"' EXIT
  trap 'exit 1' HUP INT TERM
  fetch "${from%/}/wordperch-linux-$processor" "$folder/wordperch" || fail "its program couldn't be downloaded."
  echo "$sum  $folder/wordperch" | sha256sum -c - >/dev/null 2>&1 || fail "the download isn't the program this script names."
  chmod 700 "$folder/wordperch"
  [ -z "$releases" ] || set -- --releases "$releases" "$@"
  if [ ! -t 0 ] && [ -t 1 ] && [ -r /dev/tty ]; then
    "$folder/wordperch" setup "$@" </dev/tty
  else
    "$folder/wordperch" setup "$@"
  fi
}

main "$@"

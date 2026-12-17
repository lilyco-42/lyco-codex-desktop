#!/usr/bin/env bash
# A terminal-only installer. No sudo, git clone, shell profile edits or Rust toolchain.
set -euo pipefail
umask 077
fail() { printf 'lyco-codex: %s\n' "$*" >&2; exit 1; }
version=0.2.0
upgrade=()
minimal=0
while (($#)); do
    case "$1" in
        --upgrade) upgrade=(--upgrade) ;;
        --minimal) minimal=1 ;;
        --version) (($# >= 2)) || fail 'missing version'; version=$2; shift ;;
        -h|--help) printf 'bash install.sh [--minimal] [--upgrade] [--version X.Y.Z]\n'; exit 0 ;;
        *) fail "unknown option: $1" ;;
    esac
    shift
done
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail 'expected X.Y.Z'
((EUID != 0)) || fail '请退出 su，使用普通用户 / Do not install as root'
[[ $(uname -s) == Linux ]] || fail 'Linux / Android Termux only'
arch=$(uname -m)
case $arch in x86_64|aarch64) ;; *) fail "unsupported CPU: $arch";; esac
if [[ ${PREFIX:-} == */files/usr ]]; then
    target=$arch-linux-android
    bin=$PREFIX/bin
    tmp=$PREFIX/tmp
else
    [[ ! -e /system/bin/linker64 ]] || fail 'Use a regular Termux shell'
    target=$arch-unknown-linux-gnu
    bin=${LYCO_BIN_DIR:-"$HOME/.local/bin"}
    tmp=${TMPDIR:-/tmp}
fi
[[ $bin == /* && $tmp == /* ]] || fail 'absolute path required'
for tool in curl sha256sum mktemp install; do command -v "$tool" >/dev/null || fail "missing $tool"; done
asset=lyco-codex-$target
base="https://github.com/lilyco-42/lyco-codex-desktop/releases/download/lyco-v$version"
if [[ -e $bin/lyco-codex || -L $bin/lyco-codex ]]; then
    ((${#upgrade[@]})) || fail "already installed: $bin/lyco-codex (use --upgrade)"
    [[ -f $bin/lyco-codex && ! -L $bin/lyco-codex ]] || fail 'refusing to replace link or directory'
fi
work=$(mktemp -d "$tmp/lyco-install.XXXXXXXX")
stage=''
cleanup() {
    if [[ -n $stage ]]; then rm -f -- "$stage"; fi
    rm -rf -- "$work"
}
trap cleanup EXIT
cd "$work"
get() {
    curl --proto '=https' --proto-redir '=https' -fLsS --connect-timeout 15 --retry 3 --max-time 240 -o "$1" "$base/$1"
}
verified() {
    local hash name found=''
    while read -r hash name; do
        if [[ $name == "$1" ]]; then
            [[ $hash =~ ^[0-9a-f]{64}$ && -z $found ]] || fail 'invalid checksum manifest'
            found=$hash
        fi
    done < SHA256SUMS
    [[ -n $found ]] || fail "asset missing: $1"
    get "$1"
    printf '%s  %s\n' "$found" "$1" | sha256sum -c -
    printf '%s  %s\n' "$found" "$1" >> selected.sha256
}
get SHA256SUMS
verified "$asset"
if [[ $target == *-android && $minimal == 0 ]]; then
    verified install-termux.sh
    mv selected.sha256 SHA256SUMS
    bash install-termux.sh "${upgrade[@]}"
else
    mkdir -p -- "$bin"
    stage=$(mktemp "$bin/.lyco-codex.XXXXXXXX")
    install -m 755 "$asset" "$stage"
    [[ $("$stage" --version) == "lyco-codex $version" ]] || fail 'version or platform mismatch'
    mv -fT -- "$stage" "$bin/lyco-codex"
    stage=''
fi
printf 'Installed: %s/lyco-codex\n' "$bin"
case ":$PATH:" in *":$bin:"*) printf 'lyco-codex doctor\n' ;; *) printf "export PATH=%q:\$PATH\n" "$bin" ;; esac

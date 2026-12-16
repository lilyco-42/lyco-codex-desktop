#!/data/data/com.termux/files/usr/bin/bash
# Run with bash in Termux, never su. Downloads only pinned third-party executables.
set -euo pipefail
[[ $(id -u) != 0 && ${PREFIX:-} == */files/usr ]] || { printf '请在 Termux 普通用户下安装 / Run in Termux, not su.\n' >&2; exit 1; }
cd -- "$(dirname -- "$0")"
arch=$(dpkg --print-architecture)
case "$arch" in
  aarch64) abi=arm64-v8; digest=e4392f29e9f9858772570c5bac5e5e21d64e8cd7794759c2fdffad17a3201824 ;;
  x86_64) abi=amd64; digest=b1ebbd021eef483d04395cd51178ac2e875f31aeabb6325fbcc9bed852f21692 ;;
  *) printf 'Unsupported ABI: %s\n' "$arch" >&2; exit 1 ;;
esac
exe="lyco-codex-$arch-linux-android"
[[ -f $exe ]] || { printf 'Missing %s\n' "$exe" >&2; exit 1; }
sha256sum -c SHA256SUMS
bin="$PREFIX/bin"
if [[ -e "$bin/lyco-codex" && ${1:-} != --upgrade ]]; then
    printf '已安装 / Already installed. Use --upgrade to replace lyco-codex.\n' >&2; exit 1
fi
umask 077
work=$(mktemp -d "$PREFIX/tmp/lyco.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
fetch() {
    local url=$1 sha=$2 file=$3
    curl -fLsS --proto '=https' --proto-redir '=https' --retry 3 --connect-timeout 15 --max-time 240 -o "$work/$file" "$url"
    printf '%s  %s\n' "$sha" "$work/$file" | sha256sum -c -
}
# Use Termux-signed packages for binaries that require its runtime libraries.
missing=()
for tool in git gh tmux codex; do command -v "$tool" >/dev/null || missing+=("$tool"); done
if (( ${#missing[@]} )); then
    apt-get update
    if apt-get -s upgrade | grep '^Inst openssl ' >/dev/null; then
        printf 'Termux 库需同步升级。请先执行 pkg upgrade 并重新运行安装脚本。\n' >&2; exit 1
    fi
    apt-get install -y "${missing[@]}"
fi
for tool in git gh codex; do
    "$tool" --version || { printf '请先执行 pkg upgrade 再重试 / Upgrade Termux packages first.\n' >&2; exit 1; }
done
tmux -V
if ! command -v chsrc >/dev/null; then
    if [[ $arch == aarch64 ]]; then
        fetch https://github.com/RubyMetric/chsrc/releases/download/v0.2.7/chsrc-arm64-android d50909fad7cc6149c71c088db8ba238fddb5c13b171cc8580bb8300fe236c50e chsrc
        install -m 755 "$work/chsrc" "$bin/chsrc"
    else
        printf 'chsrc: upstream Android binary is ARM64 only. Use termux-change-repo on x86_64.\n' >&2
    fi
fi
if ! command -v mihomo >/dev/null && ! command -v clash >/dev/null; then
    fetch "https://github.com/MetaCubeX/mihomo/releases/download/v1.19.35/mihomo-android-${abi}-v1.19.35.gz" "$digest" core.gz
    gzip -dc "$work/core.gz" > "$work/mihomo"
    install -m 755 "$work/mihomo" "$bin/mihomo"
fi
install -m 755 "$exe" "$work/lyco-codex"
[[ $("$work/lyco-codex" --version) == 'lyco-codex 0.1.0' ]] || { printf 'Unexpected binary version\n' >&2; exit 1; }
mv -fT -- "$work/lyco-codex" "$bin/lyco-codex"
"$bin/lyco-codex" doctor

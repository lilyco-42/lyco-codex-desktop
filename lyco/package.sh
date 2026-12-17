#!/usr/bin/env bash
# Assemble already-built local test binaries. Never let makepkg own Cargo's src/.
set -euo pipefail
cd -- "$(dirname -- "$0")"
mkdir -p out
work=$(mktemp -d "$PWD/out/pack.XXXXXXXX")
version=0.2.0
mobile="lyco-codex-$version-termux"
mkdir -p "$work/$mobile" "$work/arch/policies" "$work/arch/web" "$work/dist"
cp README.md install-termux.sh defaults.toml logo-studio.html ../LICENSE policies/LICENSE.* "$work/$mobile/"
for arch in aarch64 x86_64; do
    target="$arch-linux-android"
    install -m755 "target/$target/debug/lyco-codex" "$work/$mobile/lyco-codex-$target"
done
(cd "$work/$mobile" && sha256sum lyco-codex-* > SHA256SUMS)
tar -C "$work" -czf "$work/dist/$mobile.tar.gz" "$mobile"
cp PKGBUILD.lyco README.md ../LICENSE target/debug/lyco-codex "$work/arch/"
cp logo-studio.html "$work/arch/web/"
cp policies/LICENSE.* "$work/arch/policies/"
(cd "$work/arch" && PKGDEST="$work/dist" makepkg -d -p PKGBUILD.lyco)
cp target/debug/lyco-codex "$work/dist/lyco-codex-$version-linux-$(uname -m)"
(cd "$work/dist" && sha256sum ./*.pkg.tar.* ./*.tar.gz ./lyco-codex-*-linux-* > SHA256SUMS && sha256sum -c SHA256SUMS)
printf '%s\n' "$work/dist"

#!/usr/bin/env bash
set -euo pipefail

# WORKAROUND(velopack 1.3.39-g8d2844f): vpk ships setup and update binaries built with zip 9.0.4.
target=${1:?Expected a Rust target}
version=1.3.39-g8d2844f
tools="$PWD/artifacts/vpk"
source_dir="$PWD/artifacts/velopack"
case "$target" in
    x86_64-pc-windows-msvc) bins=(--features windows --bin setup --bin update) ;;
    aarch64-apple-darwin|x86_64-apple-darwin) bins=(--bin update) ;;
    *) echo "Unsupported release target: $target" >&2; exit 1 ;;
esac

if [[ $(cargo tree --locked -p velopack --depth 0) != "velopack v$version" ]]; then
    echo "Review the Velopack helper build when changing the SDK." >&2
    exit 1
fi
dotnet tool install vpk --version "$version" --tool-path "$tools"
"$tools/vpk" --help --skip-updates
vendor="$tools/.store/vpk/$version/vpk/$version/vendor"

lock_patch="$PWD/scripts/velopack-Cargo.lock.patch"
cd "$source_dir"
for file in Cargo.toml Cargo.lock; do
    sed "s/\"0\.0\.0-local\"/\"$version\"/g" "$file" | tr -d '\r' > "$file.tmp"
    mv "$file.tmp" "$file"
done
tr -d '\r' < "$lock_patch" | patch -f -F 0 Cargo.lock

if [[ $target == x86_64-pc-windows-msvc ]]; then
    export RUSTFLAGS='-C target-feature=+crt-static'
fi
cargo build --locked --release --target "$target" -p velopack_bins "${bins[@]}"
out="target/$target/release"
if [[ $target == x86_64-pc-windows-msvc ]]; then
    for name in setup update; do
        test -f "$vendor/${name}_x64.exe"
        install -m 755 "$out/$name.exe" "$vendor/${name}_x64.exe"
    done
else
    test -f "$vendor/UpdateMac"
    install -m 755 "$out/update" "$vendor/UpdateMac"
fi

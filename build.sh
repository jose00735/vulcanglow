#!/usr/bin/env bash
# Builds everything into dist/: the Linux program, the Windows program and the Arch installer package.
# Uses its own Rust and MinGW in .toolchain/ (downloaded on the first run); needs no root and changes nothing else.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

# The braces make bash read the whole script first, so editing it during a build is harmless.
{
T=$PWD/.toolchain
export RUSTUP_HOME=$T/rustup CARGO_HOME=$T/cargo
export PATH=$T/cargo/bin:$T/mingw/usr/bin:$PATH
mkdir -p "$T/dl" dist

# Two builds at once would trip over each other's files, so a second one waits its turn.
exec 9>"$T/lock"
flock -n 9 || { echo "Another build is running; waiting for it to finish..."; flock 9; }

if ! rustup target list --installed 2>/dev/null | grep -q x86_64-pc-windows-gnu; then
  echo "--> Rust"
  U=https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu
  curl -fsSL $U/rustup-init -o "$T/dl/rustup-init"
  echo "$(curl -fsSL $U/rustup-init.sha256 | cut -d' ' -f1)  $T/dl/rustup-init" | sha256sum -c --quiet
  chmod +x "$T/dl/rustup-init"
  "$T/dl/rustup-init" -y --no-modify-path --profile minimal -t x86_64-pc-windows-gnu
fi

if ! x86_64-w64-mingw32-gcc --version >/dev/null 2>&1; then
  echo "--> MinGW (Windows linker)"
  mkdir -p "$T/mingw"
  for url in $(pacman -Sp mingw-w64-gcc | grep /mingw-w64-); do
    f=$T/dl/$(basename "$url")
    [ -s "$f" ] || { curl -fsSL "$url" -o "$f.part"; mv "$f.part" "$f"; }
    tar xf "$f" -C "$T/mingw" usr
  done
fi

export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
echo "--> Tests"
cargo test --locked --target x86_64-unknown-linux-gnu
echo "--> Linux and Windows programs"
cargo build --locked --release --target x86_64-unknown-linux-gnu --target x86_64-pc-windows-gnu
echo "--> Arch package"
(cd packaging/arch && PKGDEST=$PWD/../../dist BUILDDIR=$T/pkg makepkg -f --nodeps --noconfirm)

cp target/x86_64-unknown-linux-gnu/release/vulcanglow dist/vulcanglow-linux-x86_64
cp target/x86_64-pc-windows-gnu/release/vulcanglow.exe dist/vulcanglow-windows-x86_64.exe
echo; ls -lh dist
exit 0
}

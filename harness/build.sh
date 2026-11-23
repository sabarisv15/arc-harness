#!/usr/bin/env bash
# Build / test the Rust port on this laptop (Git Bash). Rust GNU toolchain, no C compiler: the windows-sys crate needs
# a dlltool, and the bundled mingw dlltool cannot run without an assembler, so LLVM's llvm-ar (rustup component
# llvm-tools) is used under the name dlltool (llvm-ar acts as llvm-dlltool when called that).
set -e
cd "$(dirname "$0")"
BIN=$(ls -d ~/.rustup/toolchains/stable-x86_64-pc-windows-gnu/lib/rustlib/x86_64-pc-windows-gnu/bin)
mkdir -p .tools
[ -f .tools/dlltool.exe ] || cp "$BIN/llvm-ar.exe" .tools/dlltool.exe
export PATH="$PWD/.tools:$HOME/.cargo/bin:$BIN/self-contained:$PATH"
cargo "${@:-build}"

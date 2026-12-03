#!/usr/bin/env bash
# Run after the base WSL setup as root. The resulting tools are on the desktop harness PATH.
set -euo pipefail
umask 022

if [[ $EUID != 0 || $(uname -m) != x86_64 || ! -d /opt/arcnave/bin ]]; then
  echo 'This setup needs the x86_64 Arcnave WSL distro and its existing /opt/arcnave/bin.' >&2
  exit 1
fi

staging=$(mktemp -d /opt/arcnave/extra-tools.XXXXXX)
trap 'rm -rf -- "$staging"' EXIT

# Match the existing browser client and expose its core package via the harness NODE_PATH.
playwright_version=$(node -p "require('/usr/local/lib/node_modules/playwright/package.json').version")
npm --prefix /usr/local install --global --no-audit --no-fund "playwright-core@$playwright_version"

# Official portable release and its published SHA-256.
# https://github.com/ImageMagick/ImageMagick/releases/tag/7.1.2-36
image_version=7.1.2-36
image_archive="ImageMagick-$image_version-portable-Q16-HDRI-linux-x64.tar.xz"
image_dir="/opt/arcnave/imagemagick-$image_version-glibc"
if [[ ! -d $image_dir ]]; then
  curl --fail --location --retry 3 --output "$staging/$image_archive" \
    "https://github.com/ImageMagick/ImageMagick/releases/download/$image_version/$image_archive"
  (cd "$staging" && printf '%s  %s\n' 72c8dd0268f824f621e1628737b79d8e80bc63a5d46a69950dabb13c5de80c91 "$image_archive" | sha256sum -c -)
  mkdir "$staging/imagemagick"
  tar -xJf "$staging/$image_archive" --no-same-owner -C "$staging/imagemagick"
  mv -T "$staging/imagemagick" "$image_dir"
fi
magick_executable=$(find "$image_dir" -type f -name magick -executable -print -quit)
test -n "$magick_executable"
"$magick_executable" -version >/dev/null
ln -sfn "$magick_executable" /opt/arcnave/bin/magick

# https://rust-lang.org/tools/install documents rustup. Keep its toolchain in the
# distro's shared read-only tools tree so the sandbox's private HOME is still used for Cargo.
rust_version=1.100.1
rust_toolchain="$rust_version-x86_64-unknown-linux-gnu"
rust_dir="/opt/arcnave/rustup/toolchains/$rust_toolchain"
if [[ ! -x $rust_dir/bin/rustc || ! -x $rust_dir/bin/cargo ]]; then
  rust_url=https://static.rust-lang.org/rustup/dist/x86_64-unknown-linux-gnu/rustup-init
  curl --fail --location --retry 3 --output "$staging/rustup-init" "$rust_url"
  curl --fail --location --retry 3 --output "$staging/rustup-init.sha256" "$rust_url.sha256"
  (cd "$staging" && sha256sum -c rustup-init.sha256)
  chmod 0755 "$staging/rustup-init"
  RUSTUP_HOME=/opt/arcnave/rustup CARGO_HOME=/opt/arcnave/rustup-cargo \
    "$staging/rustup-init" -y --no-modify-path --profile minimal --default-toolchain "$rust_version"
fi
ln -sfn "$rust_dir/bin/rustc" /opt/arcnave/bin/rustc
ln -sfn "$rust_dir/bin/cargo" /opt/arcnave/bin/cargo

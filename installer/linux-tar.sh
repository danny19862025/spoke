#!/bin/sh
# Packs a built Linux program: installer/linux-tar.sh <program>
# The archive is written to target/installer/spoke-linux-x86_64.tar.gz
set -eu

program=$1
root=$(cd "$(dirname "$0")/.." && pwd)
name=spoke-linux-x86_64
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT

mkdir -p "$stage/$name" "$root/target/installer"
cp "$program" "$stage/$name/spoke"
cp "$root/installer/install.sh" "$root/assets/linux/spoke.desktop" "$root/assets/linux/spoke.svg" "$root/LICENSE" "$stage/$name/"
# Git on Windows may have given these files line endings that Linux does not accept.
sed -i 's/\r$//' "$stage/$name/install.sh" "$stage/$name/spoke.desktop"
tar -C "$stage" --owner=0 --group=0 --mode='u=rwX,go=rX' -cf "$stage/$name.tar" "$name/LICENSE" "$name/spoke.desktop" "$name/spoke.svg"
tar -C "$stage" --owner=0 --group=0 --mode=755 -rf "$stage/$name.tar" "$name/spoke" "$name/install.sh"
gzip -9nc "$stage/$name.tar" > "$root/target/installer/$name.tar.gz"

#!/bin/sh
# Make the files people download: pack.sh LINUX_PROGRAM WINDOWS_PROGRAM DIRECTORY
# Their names follow what app catalogs such as ScienceCraft read. Needs makensis, python3 and
# what appimage.sh needs.
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/../Cargo.toml")
name=nabs-launcher-$version
mkdir -p "$3"
output=$(CDPATH='' cd -- "$3" && pwd)
windows=$(CDPATH='' cd -- "$(dirname -- "$2")" && pwd)/$(basename -- "$2")

"$here/appimage.sh" "$1" "$output/$name-linux-x86_64.AppImage"
python3 - "$output/$name-windows-x64-portable.zip" \
    "$windows" nabs-launcher.exe \
    "$here/../../../LICENSE" LICENSE.txt \
    "$here/../assets/inter-LICENSE.txt" inter-LICENSE.txt <<'PYTHON'
import sys, zipfile
files = sys.argv[2:]
with zipfile.ZipFile(sys.argv[1], 'w', zipfile.ZIP_DEFLATED) as portable:
    for path, name in zip(files[::2], files[1::2]):
        portable.write(path, name)
PYTHON
(cd "$here" && makensis -V2 "-DVERSION=$version" "-DPROGRAM=$windows" \
    "-DOUTPUT=$output/$name-windows-x64-setup.exe" windows.nsi)
(cd "$output" && sha256sum "$name"-* > SHA256SUMS.txt)

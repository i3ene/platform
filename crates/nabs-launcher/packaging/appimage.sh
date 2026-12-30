#!/bin/sh
# Pack the launcher as an AppImage: appimage.sh PROGRAM OUTPUT
# Needs curl and mksquashfs. The AppImage is the published runtime followed by the files.
set -eu
runtime=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
runtime_sha256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
id=org.notbs.Launcher
crate=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

curl -fsSL --retry 3 --output "$work/runtime" "$runtime"
echo "$runtime_sha256  $work/runtime" | sha256sum --check --quiet

app=$work/app
icons=$app/usr/share/icons/hicolor/256x256/apps
install -Dm755 "$1" "$app/usr/bin/nabs-launcher"
install -Dm644 "$crate/assets/icon.png" "$icons/$id.png"
install -Dm644 "$crate/packaging/$id.desktop" "$app/usr/share/applications/$id.desktop"
install -Dm644 "$crate/../../LICENSE" "$app/usr/share/doc/nabs-launcher/LICENSE"
install -Dm644 "$crate/assets/inter-LICENSE.txt" "$app/usr/share/doc/nabs-launcher/inter-LICENSE.txt"
ln -s usr/bin/nabs-launcher "$app/AppRun"
ln -s "usr/share/applications/$id.desktop" "$app/$id.desktop"
ln -s "usr/share/icons/hicolor/256x256/apps/$id.png" "$app/$id.png"
ln -s "$id.png" "$app/.DirIcon"

mksquashfs "$app" "$work/files" -all-root -noappend -comp zstd -Xcompression-level 19 -quiet -no-progress
cat "$work/runtime" "$work/files" > "$2"
chmod 755 "$2"

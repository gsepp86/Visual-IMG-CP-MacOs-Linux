#!/usr/bin/env bash
set -euo pipefail

platform=$1
arch=$2
version=$3
binary=target/release/visualizzatore-immagini-cp
mkdir -p dist

if [[ $platform == macOS ]]; then
    app="dist/Visualizzatore Immagini CP.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    install -m755 "$binary" "$app/Contents/MacOS/visualizzatore-immagini-cp"
    cp LICENSE "$app/Contents/Resources/"
    sed "s/@VERSION@/$version/g" packaging/Info.plist > "$app/Contents/Info.plist"
    iconset=$(mktemp -d)/Visualizzatore.iconset
    mkdir -p "$iconset"
    for size in 16 32 128 256 512; do
        sips -z "$size" "$size" assets/icon.png --out "$iconset/icon_${size}x${size}.png" >/dev/null
        sips -z "$((size * 2))" "$((size * 2))" assets/icon.png --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
    done
    iconutil -c icns "$iconset" -o "$app/Contents/Resources/Visualizzatore.icns"
    rm -rf "$(dirname "$iconset")"
    plutil -lint "$app/Contents/Info.plist"
    codesign --force --sign - "$app"
    codesign --verify --strict "$app"
    ditto -c -k --sequesterRsrc --keepParent "$app" "dist/Visualizzatore-Immagini-CP-$version-$platform-$arch.zip"
else
    name="Visualizzatore-Immagini-CP-$version-$platform-$arch"
    dir="dist/$name"
    mkdir -p "$dir"
    install -m755 "$binary" "$dir/visualizzatore-immagini-cp"
    cp README.md LICENSE "$dir/"
    cp assets/icon.png "$dir/visualizzatore-immagini-cp.png"
    cp packaging/it.peppecp.VisualizzatoreImmaginiCP.desktop "$dir/"
    tar -czf "dist/$name.tar.gz" -C dist "$name"
fi

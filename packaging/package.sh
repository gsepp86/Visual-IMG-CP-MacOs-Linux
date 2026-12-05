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
    staging=$(mktemp -d)
    cp -R "$app" "$staging/"
    ln -s /Applications "$staging/Applications"
    hdiutil create -volname "Visualizzatore Immagini CP" -srcfolder "$staging" -ov -format UDZO "dist/Visualizzatore-Immagini-CP-$version-$platform-$arch.dmg"
    rm -rf "$staging"
else
    name="Visualizzatore-Immagini-CP-$version-$platform-$arch"
    dir="dist/$name"
    mkdir -p "$dir"
    install -m755 "$binary" "$dir/visualizzatore-immagini-cp"
    cp README.md LICENSE "$dir/"
    cp assets/icon.png "$dir/visualizzatore-immagini-cp.png"
    cp packaging/it.peppecp.VisualizzatoreImmaginiCP.desktop "$dir/"
    tar -czf "dist/$name.tar.gz" -C dist "$name"

    # pacchetto Debian/Ubuntu (dpkg-deb è presente sui runner Ubuntu)
    deb_arch=$([[ $arch == x86_64 ]] && echo amd64 || echo arm64)
    root="dist/deb/visualizzatore-immagini-cp_${version}_${deb_arch}"
    mkdir -p "$root/DEBIAN" "$root/usr/bin" "$root/usr/share/applications" \
        "$root/usr/share/icons/hicolor/512x512/apps" "$root/usr/share/doc/visualizzatore-immagini-cp"
    install -m755 "$binary" "$root/usr/bin/visualizzatore-immagini-cp"
    install -m644 packaging/it.peppecp.VisualizzatoreImmaginiCP.desktop "$root/usr/share/applications/"
    install -m644 assets/icon.png "$root/usr/share/icons/hicolor/512x512/apps/visualizzatore-immagini-cp.png"
    install -m644 LICENSE "$root/usr/share/doc/visualizzatore-immagini-cp/copyright"
    cat > "$root/DEBIAN/control" <<EOF
Package: visualizzatore-immagini-cp
Version: $version
Section: graphics
Priority: optional
Architecture: $deb_arch
Maintainer: Peppe CP <https://github.com/gsepp86/Visual-IMG-CP-MacOs-Linux>
Depends: libc6 (>= 2.35), libcups2 (>= 2.4), libegl1, libgl1, libwayland-client0, libxkbcommon0
Description: Visualizzatore immagini con stampa e PDF
 Lettore di immagini open source con anteprima e finestra di stampa.
EOF
    dpkg-deb --root-owner-group --build "$root" "dist/visualizzatore-immagini-cp_${version}_${deb_arch}.deb"
fi

# Maintainer: Rizky088
# Inspired by Mochy Music (https://github.com/realidkroo/mochy-music) & Mochy Music Ext
pkgname=mochy-linux
pkgver=0.1.0
pkgrel=1
pkgdesc='Native Linux ARM64/x86_64 Rust + Tauri music player inspired by Mochy Music Ext'
arch=(aarch64 x86_64)
url='https://github.com/Rizky088/Mochy-Music-Ext'
license=('GPL-3.0-or-later')
depends=(
  webkit2gtk-4.1
  gtk3
  mpv
  yt-dlp
  sqlite
  dbus
  openssl
  libayatana-appindicator
)
makedepends=(
  rust
  cargo
  nodejs
  npm
  pkgconf
)
options=(!lto)

build() {
  cd "$startdir"
  npm ci || npm install
  npm run build
  cd src-tauri
  cargo build --release --locked || cargo build --release
}

package() {
  cd "$startdir"
  install -Dm755 "src-tauri/target/release/mochy-linux" "$pkgdir/usr/bin/mochy-linux"
  install -Dm644 "CREDITS.md" "$pkgdir/usr/share/doc/$pkgname/CREDITS.md"
  install -Dm644 "LICENSE" "$pkgdir/usr/share/licenses/$pkgname/LICENSE"
  install -Dm644 /dev/stdin "$pkgdir/usr/share/applications/mochy-linux.desktop" <<'EOF'
[Desktop Entry]
Name=Mochy Linux
Comment=Sleek native Linux music player inspired by Mochy Music Ext
Exec=mochy-linux
Icon=multimedia-audio-player
Terminal=false
Type=Application
Categories=AudioVideo;Audio;Music;Player;
StartupWMClass=mochy-linux
EOF
}

#!/bin/bash
# Monta o .deb e o .AppImage a partir de um executável já compilado.
# Uso: instaladores/linux.sh caminho/do/git-larp pasta/de/saida
set -euo pipefail

programa=$(realpath "$1")
mkdir -p "$2"
saida=$(realpath "$2")
cd "$(dirname "$0")/.."
versao=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
trabalho=$(mktemp -d)
trap 'rm -rf "$trabalho"' EXIT

# Os arquivos comuns aos dois formatos.
montar() {
  install -Dm755 "$programa" "$1/usr/bin/git-larp"
  install -Dm644 instaladores/git-larp.desktop "$1/usr/share/applications/git-larp.desktop"
  for n in 32 48 128 256 512; do
    install -Dm644 "icones/$n.png" "$1/usr/share/icons/hicolor/${n}x$n/apps/git-larp.png"
  done
  install -Dm644 icones/git-larp.svg "$1/usr/share/icons/hicolor/scalable/apps/git-larp.svg"
  install -Dm644 LICENSE "$1/usr/share/doc/git-larp/copyright"
  install -Dm644 fontes/OFL.txt "$1/usr/share/doc/git-larp/OFL.txt"
}

deb="$trabalho/deb"
montar "$deb"
mkdir -p "$deb/DEBIAN"
cat > "$deb/DEBIAN/control" <<FIM
Package: git-larp
Version: $versao
Architecture: amd64
Maintainer: Davi Noah <Davi-Noah@users.noreply.github.com>
Installed-Size: $(du -sk "$deb/usr" | cut -f1)
Depends: git, libc6 (>= 2.35), libgcc-s1, libgl1, libegl1, libx11-6, libxcursor1, libxi6, libxkbcommon-x11-0, libxrandr2
Recommends: xdg-desktop-portal
Section: devel
Priority: optional
Homepage: https://github.com/Davi-Noah/Git-Larp
Description: Pareça um dev assíduo
 Faz commits automáticos em um repositório só para isso, nos dias e horários
 que você escolher. É piada, e o próprio repositório confessa.
FIM
dpkg-deb --build --root-owner-group -Zxz "$deb" "$saida/git-larp_${versao}_amd64.deb"

# O AppImage só sai se a ferramenta estiver disponível.
if [ -n "${APPIMAGETOOL:-}" ]; then
  app="$trabalho/AppDir"
  montar "$app"
  cp instaladores/git-larp.desktop icones/git-larp.svg "$app/"
  ln -s git-larp.svg "$app/.DirIcon"
  ln -s usr/bin/git-larp "$app/AppRun"
  ARCH=x86_64 "$APPIMAGETOOL" --no-appstream "$app" "$saida/Git-Larp-$versao-x86_64.AppImage"
fi

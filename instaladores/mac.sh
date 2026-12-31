#!/bin/bash
# Monta o .dmg a partir de um executável já compilado.
# Uso: instaladores/mac.sh caminho/do/git-larp pasta/de/saida
set -euo pipefail

programa=$1
mkdir -p "$2"
saida=$(cd "$2" && pwd)
versao=$(sed -n 's/^version = "\(.*\)"/\1/p' "$(dirname "$0")/../Cargo.toml" | head -1)
raiz=$(cd "$(dirname "$0")/.." && pwd)
trabalho=$(mktemp -d)
trap 'rm -rf "$trabalho"' EXIT

app="$trabalho/imagem/Git Larp.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m755 "$programa" "$app/Contents/MacOS/git-larp"
cp "$raiz/icones/git-larp.icns" "$raiz/LICENSE" "$raiz/fontes/OFL.txt" "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<FIM
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Git Larp</string>
  <key>CFBundleDisplayName</key><string>Git Larp</string>
  <key>CFBundleIdentifier</key><string>com.git-larp</string>
  <key>CFBundleExecutable</key><string>git-larp</string>
  <key>CFBundleIconFile</key><string>git-larp</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$versao</string>
  <key>CFBundleVersion</key><string>$versao</string>
  <key>CFBundleDevelopmentRegion</key><string>pt_BR</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
FIM
plutil -lint "$app/Contents/Info.plist"

# Assinatura local, sem conta de desenvolvedor da Apple. Sem ela, o app nem abre nos
# Macs com chip da Apple. Com ela, o macOS ainda pede confirmação na primeira vez.
codesign --force --sign - "$app"
codesign --verify --strict "$app"

ln -s /Applications "$trabalho/imagem/Applications"
hdiutil create -volname "Git Larp" -srcfolder "$trabalho/imagem" -format ULMO -ov \
  "$saida/Git-Larp-$versao.dmg"

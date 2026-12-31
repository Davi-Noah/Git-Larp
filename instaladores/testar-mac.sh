#!/bin/bash
# Instala o .dmg e faz um commit pelo app em segundo plano. Roda na máquina
# descartável do GitHub Actions: apaga a configuração do Git Larp da pessoa.
set -euo pipefail
conferir() {
  local texto=$1
  shift
  if "$@"; then echo "ok: $texto"; else echo "FALHOU: $texto"; exit 1; fi
}

hdiutil attach -nobrowse -mountpoint /tmp/git-larp-dmg dist/*.dmg
cp -R "/tmp/git-larp-dmg/Git Larp.app" /Applications/
hdiutil detach /tmp/git-larp-dmg
programa="/Applications/Git Larp.app/Contents/MacOS/git-larp"
lipo -info "$programa"

raiz="$(mktemp -d)/ensaio com espaço"
mkdir -p "$raiz"
git init -q --bare -b main "$raiz/remoto.git"
git init -q -b main "$raiz/repo"
git -C "$raiz/repo" remote add origin "$raiz/remoto.git"
pasta="$HOME/.config/git-larp"
mkdir -p "$pasta"
cat > "$pasta/config.json" <<FIM
{"repo": "$raiz/repo", "email": "fulano@exemplo.com", "min": 30, "max": 30, "folga": 0,
 "inicio": "00:00", "fim": "23:59", "fuso": "Etc/GMT+12", "persona": "dev-ia", "seed": "ensaio",
 "criadoEm": "$(date -u -v-20H +%Y-%m-%dT%H:%M:%SZ)"}
FIM
"$programa" --fundo &
fundo=$!
sleep 15
cat "$pasta/larp.log"
conferir "segundo plano continua aberto" kill -0 $fundo
conferir "commits enviados" test "$(git -C "$raiz/remoto.git" rev-list --count main)" -gt 0
conferir "ícone na barra de menus" test "$(grep -c bandeja "$pasta/larp.log")" -eq 0
ps -o rss= -p $fundo | awk '{printf "memória: %.1f MB\n", $1 / 1024}'

# Com o segundo plano aberto, o macOS não cria outro processo: só avisa o que existe.
open -a "Git Larp"
sleep 6
conferir "clicar no app abre a janela" test "$(pgrep -x git-larp | wc -l)" -eq 2
open -a "Git Larp"
sleep 4
conferir "clicar de novo não abre outra" test "$(pgrep -x git-larp | wc -l)" -eq 2
pkill -x git-larp || true
rm -rf "$pasta" "/Applications/Git Larp.app"

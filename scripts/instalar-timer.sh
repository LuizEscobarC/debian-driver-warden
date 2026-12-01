#!/usr/bin/env bash
# Instala (ou remove com --remover) o timer systemd de USUÁRIO que roda a autoanálise
# toda segunda às 10h e 15 min após o boot. Não precisa de root.
set -euo pipefail
RAIZ=$(cd "$(dirname "$0")/.." && pwd)
DEST="$HOME/.config/systemd/user"

if [[ "${1:-}" == "--remover" ]]; then
  systemctl --user disable --now governanca-analise.timer 2>/dev/null || true
  rm -f "$DEST"/governanca-analise.{service,timer}
  systemctl --user daemon-reload
  echo "Timer removido."
  exit 0
fi

mkdir -p "$DEST" "$RAIZ/relatorios"
sed "s|%h/governanca-debian|$RAIZ|g" "$RAIZ/systemd/governanca-analise.service" > "$DEST/governanca-analise.service"
cp "$RAIZ/systemd/governanca-analise.timer" "$DEST/"
systemctl --user daemon-reload
systemctl --user enable --now governanca-analise.timer
systemctl --user list-timers governanca-analise.timer --no-pager

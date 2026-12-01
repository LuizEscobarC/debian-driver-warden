#!/usr/bin/env bash
# atualizar.sh — atualização governada de pacotes, drivers e firmware (Debian 13).
#
# Uso:
#   scripts/atualizar.sh                 # SIMULAÇÃO (padrão): mostra o que seria feito, não altera nada
#   scripts/atualizar.sh --aplicar       # aplica: repositórios, apt full-upgrade, driver NVIDIA, DKMS, MOK
#   scripts/atualizar.sh --aplicar --firmware
#                                        # também grava firmware via fwupd (BIOS, SSD...). Exige tomada.
# Opções:
#   --sem-nvidia     não instala/verifica o driver proprietário NVIDIA
#   -h, --help       esta ajuda
#
# Com --aplicar o script se reexecuta como root via pkexec (janela gráfica de senha) ou sudo.
# Log: /var/log/governanca-debian/atualizar-AAAAMMDD-HHMMSS.log

set -euo pipefail
export LC_ALL=C.UTF-8 PATH="$PATH:/usr/sbin:/sbin" DEBIAN_FRONTEND=noninteractive

APLICAR=0 FIRMWARE=0 NVIDIA=1
for arg in "$@"; do
  case "$arg" in
    --aplicar)    APLICAR=1 ;;
    --firmware)   FIRMWARE=1 ;;
    --sem-nvidia) NVIDIA=0 ;;
    -h|--help)    sed -n '2,16p' "$0"; exit 0 ;;
    *) echo "Opção desconhecida: $arg" >&2; exit 64 ;;
  esac
done

if (( FIRMWARE && ! APLICAR )); then
  echo "--firmware só vale junto com --aplicar (em simulação, o firmware já é listado)." >&2
fi

log()   { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }
nota()  { printf '    %s\n' "$*"; }
alerta(){ printf '\033[1;33m[!] %s\033[0m\n' "$*"; }

# ------------------------------------------------------------------ SIMULAÇÃO
if (( ! APLICAR )); then
  log "MODO SIMULAÇÃO: nada será alterado (use --aplicar)"
  log "Pacotes que seriam atualizados (cache local do apt)"
  apt-get -s -o Debug::NoLocking=1 full-upgrade 2>/dev/null | grep -E '^Inst|^Remv' || nota "nenhum"
  if (( NVIDIA )) && lspci -d 10de: 2>/dev/null | grep -q .; then
    log "Driver NVIDIA"
    if dpkg -s nvidia-driver >/dev/null 2>&1; then nota "nvidia-driver já instalado"; else nota "seria instalado: nvidia-driver nvidia-kernel-dkms linux-headers-amd64"; fi
  fi
  if command -v fwupdmgr >/dev/null; then
    log "Firmware (fwupd)"
    fwupdmgr get-updates 2>/dev/null | tail -n +1 || true
  fi
  log "Fim da simulação"
  exit 0
fi

# ------------------------------------------------------------------ ELEVAÇÃO
if (( EUID != 0 )); then
  SELF=$(readlink -f "$0")
  if [[ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]] && command -v pkexec >/dev/null; then
    exec pkexec "$SELF" "$@"
  else
    exec sudo "$SELF" "$@"
  fi
fi

umask 077   # o log pode conter a senha temporária do MOK
LOGDIR=/var/log/governanca-debian
mkdir -p "$LOGDIR"
LOG="$LOGDIR/atualizar-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee -a "$LOG") 2>&1
log "Início: $(date -Is) · log em $LOG"

# ------------------------------------------------------------------ 1. Repositórios
log "1. Repositórios Debian (contrib, non-free, non-free-firmware)"
SRC=/etc/apt/sources.list
if [[ -f "$SRC" ]] && grep -qE '^deb .*debian.* main non-free-firmware$' "$SRC"; then
  cp -a "$SRC" "$SRC.bak-$(date +%Y%m%d-%H%M%S)"
  sed -i -E '/debian/ s/ main non-free-firmware$/ main contrib non-free non-free-firmware/' "$SRC"
  nota "componentes adicionados (backup salvo ao lado)"
else
  nota "nada a mudar"
fi

# ------------------------------------------------------------------ 2. Pacotes
log "2. apt update + full-upgrade"
apt-get update
apt-get -y -o Dpkg::Options::=--force-confold full-upgrade

# ------------------------------------------------------------------ 3. NVIDIA
if (( NVIDIA )) && lspci -d 10de: 2>/dev/null | grep -q .; then
  log "3. Driver NVIDIA (proprietário via DKMS)"
  apt-get -y install linux-headers-amd64 "linux-headers-$(uname -r)" nvidia-kernel-dkms nvidia-driver firmware-misc-nonfree
  dkms autoinstall || alerta "dkms autoinstall retornou erro; veja o log"
  dkms status
else
  log "3. Driver NVIDIA: pulado"
fi

# ------------------------------------------------------------------ 4. Secure Boot / MOK
log "4. Secure Boot / chave DKMS"
REINICIAR=0
SENHA_MOK=""
if mokutil --sb-state 2>/dev/null | grep -q enabled && [[ -f /var/lib/dkms/mok.pub ]]; then
  TESTE=$(mokutil --test-key /var/lib/dkms/mok.pub 2>/dev/null || true)
  if [[ "$TESTE" == *"already enrolled"* ]]; then
    nota "chave DKMS já registrada"
  else
    SENHA_MOK=$(tr -dc '0-9' < /dev/urandom | head -c 8)
    printf '%s\n%s\n' "$SENHA_MOK" "$SENHA_MOK" | mokutil --import /var/lib/dkms/mok.pub
    mokutil --timeout -1   # tela azul espera o usuário, sem passar sozinha
    REINICIAR=1
    nota "chave colocada na fila de registro"
  fi
else
  nota "Secure Boot desligado ou sem chave DKMS: nada a fazer"
fi

# ------------------------------------------------------------------ 5. Firmware
log "5. Firmware (fwupd / LVFS)"
fwupdmgr refresh --force || alerta "falha ao baixar metadados do LVFS"
if (( FIRMWARE )); then
  if grep -qs 1 /sys/class/power_supply/A*/online; then
    fwupdmgr update -y --no-reboot-check && REINICIAR=1 || alerta "fwupdmgr update retornou erro (ou nada a atualizar)"
  else
    alerta "Notebook fora da tomada: gravação de firmware CANCELADA por segurança"
  fi
else
  fwupdmgr get-updates || true
  nota "gravação de firmware não solicitada (use --firmware)"
fi

[[ -f /var/run/reboot-required ]] && REINICIAR=1

# ------------------------------------------------------------------ Resumo
log "Concluído: $(date -Is)"
if (( REINICIAR )); then
  alerta "REINICIE o computador para concluir."
fi
if [[ -n "$SENHA_MOK" ]]; then
  cat <<EOF

  ┌────────────────────────────────────────────────────────────┐
  │ No reboot aparece a tela azul "Perform MOK management":    │
  │   Enroll MOK → Continue → Yes → senha: $SENHA_MOK            │
  │ NÃO escolha "Continue boot", senão o driver não carrega.   │
  └────────────────────────────────────────────────────────────┘
EOF
fi

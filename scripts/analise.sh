#!/usr/bin/env bash
# analise.sh — autoanálise SOMENTE LEITURA de drivers, firmware e atualizações.
# Não precisa de root. Não altera nada no sistema.
#
# Uso: scripts/analise.sh [-o arquivo.md]
# Saída: relatório Markdown (stdout ou arquivo).
# Código de saída: 0 = tudo OK | 1 = há avisos | 2 = há falhas

set -uo pipefail
export LC_ALL=C.UTF-8 PATH="$PATH:/usr/sbin:/sbin"

SAIDA=""
while getopts "o:h" opt; do
  case "$opt" in
    o) SAIDA="$OPTARG" ;;
    h) sed -n '2,8p' "$0"; exit 0 ;;
    *) exit 64 ;;
  esac
done

AVISOS=0
FALHAS=0
RESUMO=()

ok()    { RESUMO+=("| ✅ | $1 | $2 |"); }
aviso() { RESUMO+=("| ⚠️ | $1 | $2 |"); AVISOS=$((AVISOS + 1)); }
falha() { RESUMO+=("| ❌ | $1 | $2 |"); FALHAS=$((FALHAS + 1)); }
tem()   { command -v "$1" >/dev/null 2>&1; }
bloco() { printf '\n### %s\n\n```\n' "$1"; cat; printf '```\n'; }

DETALHES=$(mktemp)
trap 'rm -f "$DETALHES"' EXIT

{
  # ---------------------------------------------------------------- Sistema
  KERNEL=$(uname -r)
  {
    echo "Debian:  $(cat /etc/debian_version 2>/dev/null)"
    echo "Kernel:  $KERNEL"
    echo "Modelo:  $(cat /sys/class/dmi/id/sys_vendor /sys/class/dmi/id/product_name 2>/dev/null | paste -sd' ')"
    echo "BIOS:    $(cat /sys/class/dmi/id/bios_version 2>/dev/null) ($(cat /sys/class/dmi/id/bios_date 2>/dev/null))"
    echo "CPU:     $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
    echo "Microcode: $(grep -m1 microcode /proc/cpuinfo | awk '{print $3}')"
    echo "Sessão:  ${XDG_SESSION_TYPE:-?} / ${XDG_CURRENT_DESKTOP:-?}"
  } | bloco "Sistema"

  # ---------------------------------------------------------------- Dispositivos
  if tem lspci; then
    lspci -k | grep -A3 -Ei 'vga|3d controller|display|network|ethernet|audio' \
      | grep -Ev 'Subsystem' | bloco "Dispositivos e drivers em uso"

    SEM_DRIVER=$(lspci -k | awk '
        /^[0-9a-f]/ { if (dev && !drv && dev ~ /VGA|3D|Network|Ethernet|Audio/) print dev; dev=$0; drv=0; next }
        /Kernel driver in use/ { drv=1 }
        END { if (dev && !drv && dev ~ /VGA|3D|Network|Ethernet|Audio/) print dev }')
    if [[ -n "$SEM_DRIVER" ]]; then
      falha "Dispositivos" "Sem driver carregado: $(echo "$SEM_DRIVER" | cut -c1-80 | paste -sd';')"
    else
      ok "Dispositivos" "Vídeo, rede e áudio com driver carregado"
    fi
  fi

  # ---------------------------------------------------------------- NVIDIA
  if lspci 2>/dev/null | grep -qi 'nvidia'; then
    DRV_NV=$(lspci -k -d 10de: 2>/dev/null | awk -F': ' '/Kernel driver in use/{print $2; exit}')
    if [[ "$DRV_NV" == "nvidia" ]] && tem nvidia-smi && nvidia-smi >/dev/null 2>&1; then
      nvidia-smi --query-gpu=name,driver_version,pstate,temperature.gpu,power.draw,memory.used,memory.total \
        --format=csv 2>&1 | bloco "GPU NVIDIA"
      ok "GPU NVIDIA" "Driver proprietário $(nvidia-smi --query-gpu=driver_version --format=csv,noheader | head -1) ativo"
    elif [[ "$DRV_NV" == "nouveau" ]]; then
      aviso "GPU NVIDIA" "Usando nouveau (sem CUDA). Rode /atualizar para instalar o driver proprietário"
    else
      falha "GPU NVIDIA" "Driver nvidia não carregado (driver atual: ${DRV_NV:-nenhum}). Ver Secure Boot/MOK e DKMS"
    fi
  fi

  # ---------------------------------------------------------------- Secure Boot / MOK / DKMS
  if tem mokutil; then
    SB=$(mokutil --sb-state 2>&1 | head -1)
    MOK_TESTE=""
    [[ -f /var/lib/dkms/mok.pub ]] && MOK_TESTE=$(mokutil --test-key /var/lib/dkms/mok.pub 2>/dev/null || true)
    MOK_PENDENTE=0
    compgen -G '/sys/firmware/efi/efivars/MokNew-*' >/dev/null && MOK_PENDENTE=1
    {
      echo "$SB"
      if [[ -f /var/lib/dkms/mok.pub ]]; then
        echo "Chave DKMS: $(echo "$MOK_TESTE" | tail -1)"
      else
        echo "Chave DKMS: /var/lib/dkms/mok.pub não existe"
      fi
      (( MOK_PENDENTE )) && echo "Registro de MOK PENDENTE (confirmar na tela azul no próximo boot)"
    } | bloco "Secure Boot / MOK"

    if [[ "$SB" == *enabled* && -f /var/lib/dkms/mok.pub ]]; then
      if [[ "$MOK_TESTE" == *"already enrolled"* ]]; then
        ok "Secure Boot" "Ativo, chave DKMS registrada"
      elif (( MOK_PENDENTE )); then
        aviso "Secure Boot" "Chave DKMS pendente: reinicie e escolha Enroll MOK"
      else
        falha "Secure Boot" "Chave DKMS NÃO registrada: módulos DKMS não vão carregar"
      fi
    else
      ok "Secure Boot" "$SB"
    fi
  fi

  if tem dkms; then
    DK=$(dkms status 2>&1)
    echo "${DK:-(nenhum módulo DKMS)}" | bloco "DKMS"
    if [[ -n "$DK" ]] && ! echo "$DK" | grep -q "$KERNEL.*installed"; then
      falha "DKMS" "Nenhum módulo instalado para o kernel em uso ($KERNEL)"
    elif [[ -n "$DK" ]]; then
      ok "DKMS" "Módulos instalados para $KERNEL"
    fi
    if ! dpkg -s "linux-headers-$KERNEL" >/dev/null 2>&1; then
      [[ -n "$DK" ]] && falha "Headers" "linux-headers-$KERNEL ausente: DKMS não compila"
    fi
  fi

  # ---------------------------------------------------------------- Repositórios
  FONTES=$(grep -rhs '^deb \|^Components:' /etc/apt/sources.list /etc/apt/sources.list.d/ | grep -E 'debian|Components' || true)
  if echo "$FONTES" | grep -q 'non-free-firmware'; then
    ok "Repositórios" "non-free-firmware habilitado"
  else
    falha "Repositórios" "non-free-firmware ausente: firmwares não recebem atualização"
  fi

  # ---------------------------------------------------------------- Pacotes
  CACHE=$(find /var/lib/apt/lists -maxdepth 1 -name '*InRelease' -printf '%T@\n' 2>/dev/null | sort -n | tail -1)
  IDADE_DIAS=$(( ( $(date +%s) - ${CACHE%.*} ) / 86400 ))
  PEND=$(apt list --upgradable 2>/dev/null | grep -v '^Listing\|^Listando' || true)
  N_PEND=$(echo -n "$PEND" | grep -c . || true)
  { echo "Cache do apt: $IDADE_DIAS dia(s)"; echo "${PEND:-(nenhum pacote pendente)}"; } | bloco "Atualizações de pacotes"
  if (( N_PEND > 0 )); then
    aviso "Pacotes" "$N_PEND pacote(s) para atualizar"
  elif (( IDADE_DIAS > 7 )); then
    aviso "Pacotes" "Cache do apt com $IDADE_DIAS dias: resultado pode estar desatualizado"
  else
    ok "Pacotes" "Nenhuma atualização pendente (cache de $IDADE_DIAS dia(s))"
  fi

  # Firmware empacotado (firmware-*, microcode)
  dpkg -l 'firmware-*' 'intel-microcode' 'amd64-microcode' 2>/dev/null | awk '/^ii/{print $2, $3}' \
    | bloco "Pacotes de firmware instalados"

  # Kernels antigos
  N_KERNELS=$(dpkg -l 'linux-image-[0-9]*' 2>/dev/null | grep -c '^ii' || true)
  if (( N_KERNELS > 2 )); then
    aviso "Kernels" "$N_KERNELS kernels instalados: considere apt autoremove"
  fi

  # ---------------------------------------------------------------- fwupd (BIOS, SSD, etc.)
  if tem fwupdmgr; then
    # Sem números de série no relatório.
    fwupdmgr get-devices --no-unreported-check 2>/dev/null \
      | grep -E '^[├└│ ]*[├└]─|Versão atual|Current version' \
      | bloco "Dispositivos de firmware (fwupd)"
    FW_JSON=$(fwupdmgr get-updates --json 2>/dev/null || echo '{}')
    N_FW=$(echo "$FW_JSON" | jq '[.Devices[]? | select((.Releases // []) | length > 0)] | length' 2>/dev/null || echo 0)
    if (( N_FW > 0 )); then
      echo "$FW_JSON" | jq -r '.Devices[] | select((.Releases // []) | length > 0) | "\(.Name): \(.Version) -> \(.Releases[0].Version)"' \
        | bloco "Atualizações de firmware disponíveis"
      aviso "Firmware" "$N_FW dispositivo(s) com firmware novo (rode /atualizar com --firmware)"
    else
      ok "Firmware" "BIOS/SSD/demais sem atualização no LVFS (metadados locais)"
    fi
  fi

  # ---------------------------------------------------------------- Erros
  ERROS=$(journalctl -b -k -p err --no-pager -q 2>/dev/null | grep -iE 'firmware|nvidia|i915|iwlwifi|sof|r8169|dkms' | tail -15 || true)
  if [[ -n "$ERROS" ]]; then
    echo "$ERROS" | bloco "Erros de driver/firmware no boot atual"
    aviso "Log do kernel" "$(echo "$ERROS" | wc -l) erro(s) de driver/firmware neste boot"
  else
    ok "Log do kernel" "Sem erros de driver/firmware neste boot"
  fi

  FALHOS=$(systemctl --failed --no-legend --plain 2>/dev/null | awk '{print $1}' | paste -sd' ')
  [[ -n "$FALHOS" ]] && aviso "systemd" "Unidades com falha: $FALHOS"

  # ---------------------------------------------------------------- Disco
  USO=$(df --output=pcent / | tail -1 | tr -dc '0-9')
  if (( USO > 90 )); then falha "Disco" "/ com ${USO}% de uso"; else ok "Disco" "/ com ${USO}% de uso"; fi
} > "$DETALHES"

if (( FALHAS > 0 )); then STATUS="❌ FALHAS: $FALHAS · avisos: $AVISOS"; COD=2
elif (( AVISOS > 0 )); then STATUS="⚠️ AVISOS: $AVISOS"; COD=1
else STATUS="✅ Tudo em dia"; COD=0; fi

relatorio() {
  echo "# Autoanálise — $(hostname) — $(date '+%Y-%m-%d %H:%M')"
  echo
  echo "**Status:** $STATUS"
  echo
  echo "| | Item | Resultado |"
  echo "|---|---|---|"
  printf '%s\n' "${RESUMO[@]}"
  echo
  echo "## Detalhes"
  cat "$DETALHES"
}

if [[ -n "$SAIDA" ]]; then
  mkdir -p "$(dirname "$SAIDA")"
  relatorio > "$SAIDA"
  echo "$STATUS — relatório em $SAIDA"
else
  relatorio
fi
exit "$COD"

#!/usr/bin/env bash
# PreToolUse (Bash): bloqueia comandos que podem inutilizar o boot, o disco ou o Secure Boot.
# Saída 2 = bloqueia e devolve o motivo ao Claude.
set -uo pipefail

CMD=$(jq -r '.tool_input.command // empty')
[[ -z "$CMD" ]] && exit 0

bloquear() {
  echo "BLOQUEADO pela governança (.claude/hooks/guarda.sh): $1" >&2
  echo "Se for realmente necessário, peça ao usuário para rodar manualmente." >&2
  exit 2
}

# Disco / partições / sistema de arquivos
grep -qE '(^|[;&|[:space:]])(dd|mkfs(\.[a-z0-9]+)?|wipefs|fdisk|sfdisk|parted|gdisk|sgdisk|blkdiscard|shred)([[:space:]]|$)' <<<"$CMD" \
  && bloquear "operação direta em disco/partição"
grep -qE 'rm[[:space:]]+-[a-zA-Z]*[rR][a-zA-Z]*f?[[:space:]]+(/|/\*|/(boot|etc|usr|lib|var|home)/?)([[:space:]]|$)' <<<"$CMD" \
  && bloquear "remoção recursiva de diretório do sistema"

# Boot / UEFI / Secure Boot
grep -qE 'mokutil[[:space:]].*(--disable-validation|--delete|--reset|--revoke-import)' <<<"$CMD" \
  && bloquear "alteração destrutiva do MOK / desligar validação do Secure Boot"
grep -qE 'efibootmgr[[:space:]].*(-B|--delete-bootnum|-o|--bootorder|-c|--create)' <<<"$CMD" \
  && bloquear "alteração de entradas de boot UEFI"
grep -qE '(chattr|rm|mv)[^|;&]*/sys/firmware/efi/efivars' <<<"$CMD" \
  && bloquear "escrita em variáveis EFI"

# Firmware: só pelo script governado (que exige tomada)
grep -qE 'fwupdmgr[[:space:]]+(install|update|upgrade|downgrade|reinstall|switch-branch)' <<<"$CMD" \
  && ! grep -q 'scripts/atualizar.sh' <<<"$CMD" \
  && bloquear "gravação de firmware fora de scripts/atualizar.sh --aplicar --firmware"

# Pacotes críticos
grep -qE 'apt(-get)?[[:space:]]+(-y[[:space:]]+)?(purge|remove)[^;&|]*(linux-image|grub|shim|systemd|nvidia-kernel)' <<<"$CMD" \
  && bloquear "remoção de kernel/bootloader/driver"

# Kernel do backports: 6.16+ quebra o driver NVIDIA 550 (DKMS não compila). Ver docs/comunidade-rtx3050-debian13.md
if grep -qE '(trixie-backports|bpo)' <<<"$CMD" && grep -qE 'linux-(image|headers)' <<<"$CMD"; then
  NV=$(dpkg-query -W -f='${Version}' nvidia-kernel-dkms 2>/dev/null || true)
  if [[ -n "$NV" && "${NV%%.*}" -lt 580 ]]; then
    bloquear "kernel do backports com driver NVIDIA ${NV%%.*} instalado (kernel 6.16+ exige driver 580+)"
  fi
fi

# nvidia-drm modeset=1 com driver < 580 congelou este notebook (incidente 2026-12-01)
if grep -qE 'nvidia[-_]drm[. ]+.*modeset=1|nvidia[-_]drm\.modeset=1' <<<"$CMD"; then
  NV=$(dpkg-query -W -f='${Version}' nvidia-kernel-dkms 2>/dev/null || true)
  if [[ -n "$NV" && "${NV%%.*}" -lt 580 ]]; then
    bloquear "nvidia-drm modeset=1 com driver ${NV%%.*}: causou Oops em rm_acpi_notify e congelamento (docs/historico/2026-12-01-congelamento-nvidia-modeset.md)"
  fi
fi

# Instalador .run da NVIDIA conflita com os pacotes Debian
grep -qE 'NVIDIA-Linux-.*\.run' <<<"$CMD" && bloquear "instalador .run da NVIDIA (use os pacotes do Debian)"

# Repositórios de fora do Debian sem revisão
grep -qE '(add-apt-repository|curl[^|]*\|[[:space:]]*(sudo[[:space:]]+)?(ba)?sh)' <<<"$CMD" \
  && bloquear "repositório externo ou script remoto executado sem revisão"

exit 0

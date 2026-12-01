#!/usr/bin/env bash
# analise.sh — autoanálise SOMENTE LEITURA de todos os dispositivos, drivers, firmware e atualizações.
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
info()  { RESUMO+=("| ℹ️ | $1 | $2 |"); }
aviso() { RESUMO+=("| ⚠️ | $1 | $2 |"); AVISOS=$((AVISOS + 1)); }
falha() { RESUMO+=("| ❌ | $1 | $2 |"); FALHAS=$((FALHAS + 1)); }
tem()   { command -v "$1" >/dev/null 2>&1; }
ler()   { cat "$1" 2>/dev/null; }
bloco() { printf '\n### %s\n\n```\n' "$1"; cat; printf '```\n'; }
secao() { printf '\n## %s\n' "$1"; }
# versão "a.b" -> inteiro comparável (6.12 -> 612)
vnum()  { awk -F. '{printf "%d%02d", $1, $2}' <<<"$1"; }

DETALHES=$(mktemp)
trap 'rm -f "$DETALHES"' EXIT

KERNEL=$(uname -r)
SESSAO="${XDG_SESSION_TYPE:-}"
[[ -z "$SESSAO" && -n "${WAYLAND_DISPLAY:-}" ]] && SESSAO=wayland
[[ -z "$SESSAO" && -n "${DISPLAY:-}" ]] && SESSAO=x11
TEM_NVIDIA=0
lspci -d 10de: 2>/dev/null | grep -qiE 'vga|3d' && TEM_NVIDIA=1
NV_ATIVO=0
NV_VER=""

{
  # ================================================================ SISTEMA
  secao "Sistema"
  {
    echo "Debian:    $(ler /etc/debian_version)"
    echo "Kernel:    $KERNEL"
    echo "Modelo:    $(ler /sys/class/dmi/id/sys_vendor) $(ler /sys/class/dmi/id/product_name)"
    echo "BIOS:      $(ler /sys/class/dmi/id/bios_version) ($(ler /sys/class/dmi/id/bios_date))"
    echo "CPU:       $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
    echo "Microcode: $(grep -m1 microcode /proc/cpuinfo | awk '{print $3}')"
    echo "Memória:   $(free -h | awk '/^Mem/{print $2" total, "$7" disponível"}')"
    echo "Sessão:    ${SESSAO:-sem sessão gráfica} / ${XDG_CURRENT_DESKTOP:-?}"
    echo "TPM:       $( [[ -e /sys/class/tpm/tpm0 ]] && echo "versão $(ler /sys/class/tpm/tpm0/tpm_version_major)" || echo ausente)"
  } | bloco "Identificação"

  # ================================================================ PCI
  secao "Dispositivos PCI"
  lspci -k | awk '
    /^[0-9a-f]/ { if (dev) print dev " => " (drv ? drv : "(sem driver)"); dev=$0; drv=""; next }
    /Kernel driver in use/ { sub(/.*: /, ""); drv=$0 }
    END { if (dev) print dev " => " (drv ? drv : "(sem driver)") }' | bloco "Todos os dispositivos PCI e driver em uso"

  # Classes que não precisam de driver próprio
  BENIGNOS='Host bridge|RAM memory|ISA bridge|SPI \(flash\)'
  SEM_DRV=$(lspci -k | awk '
    /^[0-9a-f]/ { if (dev && !drv) print dev; dev=$0; drv=0; next }
    /Kernel driver in use/ { drv=1 }
    END { if (dev && !drv) print dev }' | grep -Ev "$BENIGNOS" || true)
  N_PCI=$(lspci | wc -l)
  if [[ -n "$SEM_DRV" ]]; then
    falha "PCI" "Sem driver: $(cut -d' ' -f2- <<<"$SEM_DRV" | cut -c1-60 | paste -sd';')"
  else
    ok "PCI" "$N_PCI dispositivos; todos os que precisam de driver estão com driver"
  fi

  # ================================================================ USB
  secao "Dispositivos USB"
  if tem lsusb; then
    lsusb | grep -v 'root hub' | cut -d' ' -f6- | bloco "Dispositivos USB"
    lsusb -t 2>/dev/null | grep -v 'Class=Hub' | sed 's/^ *//' | bloco "Interfaces USB e drivers"
    USB_SEM=$(lsusb -t 2>/dev/null | grep -v 'Class=Hub' | grep -E 'Driver=(\[none\]|$)' || true)
    if [[ -n "$USB_SEM" ]]; then
      aviso "USB" "$(wc -l <<<"$USB_SEM") interface(s) USB sem driver"
    else
      ok "USB" "$(lsusb | grep -vc 'root hub') dispositivos, todas as interfaces com driver"
    fi
    # Autosuspend em dispositivos de entrada causa atraso no 1º toque
    for d in /sys/bus/usb/devices/[0-9]*-[0-9]*; do
      [[ -f "$d/product" && -f "$d/power/control" ]] || continue
      if grep -qs '03' "$d"/*/bInterfaceClass && [[ "$(ler "$d/power/control")" == auto ]]; then
        aviso "USB entrada" "$(ler "$d/product") com autosuspend (power/control=auto): pode causar lag"
      fi
    done
  fi

  # ================================================================ VÍDEO / NVIDIA
  secao "Vídeo"
  if (( TEM_NVIDIA )); then
    DRV_NV=$(lspci -k -d 10de: 2>/dev/null | awk -F': ' '/Kernel driver in use/{print $2; exit}')
    if [[ "$DRV_NV" == "nvidia" ]] && tem nvidia-smi && nvidia-smi >/dev/null 2>&1; then
      NV_ATIVO=1
      NV_VER=$(nvidia-smi --query-gpu=driver_version --format=csv,noheader | head -1)
      nvidia-smi --query-gpu=name,driver_version,pstate,temperature.gpu,power.draw,enforced.power.limit,power.default_limit,power.max_limit,memory.used,memory.total,clocks_event_reasons.active \
        --format=csv 2>&1 | bloco "GPU NVIDIA"
      ok "GPU NVIDIA" "Driver proprietário $NV_VER ativo"
    elif [[ "$DRV_NV" == "nouveau" ]]; then
      aviso "GPU NVIDIA" "Usando nouveau (sem CUDA). Rode /atualizar para instalar o driver proprietário"
    else
      falha "GPU NVIDIA" "Driver nvidia não carregado (driver atual: ${DRV_NV:-nenhum}). Ver Secure Boot/MOK e DKMS"
    fi
  fi

  # --- Compatibilidade kernel x driver (comunidade: kernel 6.16+ exige driver 580+)
  NV_PKG=$(dpkg-query -W -f='${Version}' nvidia-kernel-dkms 2>/dev/null || true)
  [[ -z "$NV_PKG" ]] && NV_PKG=$(dpkg-query -W -f='${Version}' nvidia-open-kernel-dkms 2>/dev/null || true)
  if [[ -n "$NV_PKG" ]]; then
    NV_MAJOR=${NV_PKG%%.*}
    KVER=$(grep -oE '^[0-9]+\.[0-9]+' <<<"$KERNEL")
    if (( NV_MAJOR < 580 )) && (( $(vnum "$KVER") >= 616 )); then
      falha "Kernel x driver" "Kernel $KVER com driver $NV_MAJOR: kernel 6.16+ exige driver 580+ (DKMS não compila)"
    else
      ok "Kernel x driver" "Kernel $KVER compatível com driver NVIDIA $NV_MAJOR"
    fi
    BPO=$(dpkg-query -W -f='${Package} ${Version}\n' 'linux-image-*' 2>/dev/null | grep 'bpo' || true)
    [[ -n "$BPO" ]] && aviso "Kernel backports" "Kernel do backports instalado: $(head -1 <<<"$BPO"). Incompatível com driver 550"
  fi

  # --- Parâmetros do driver (problemas conhecidos da comunidade)
  if (( NV_ATIVO )) && [[ -r /proc/driver/nvidia/params ]]; then
    P=/proc/driver/nvidia/params
    PRESERVE=$(awk -F': ' '/^PreserveVideoMemoryAllocations/{print $2}' "$P")
    GSP=$(awk -F': ' '/^EnableGpuFirmware:/{print $2}' "$P")
    DPM=$(awk -F': ' '/^DynamicPowerManagement:/{print $2}' "$P")
    MODESET=$(ler /sys/module/nvidia_drm/parameters/modeset)   # só root lê; senão deduz da config
    if [[ -z "$MODESET" ]]; then
      if grep -qs 'nvidia-drm.modeset=1' /proc/cmdline || grep -rqsE '^options +nvidia[-_]drm .*modeset=1' /etc/modprobe.d/; then
        MODESET="Y (configurado)"; else MODESET="N (não configurado)"; fi
    fi
    SUSP=$(systemctl is-enabled nvidia-suspend.service 2>/dev/null || echo ausente)
    POWERD=$(systemctl is-active nvidia-powerd.service 2>/dev/null || true)
    {
      echo "PreserveVideoMemoryAllocations: $PRESERVE"
      echo "nvidia-suspend.service:         $SUSP"
      echo "EnableGpuFirmware (GSP):        $GSP"
      echo "DynamicPowerManagement:         $DPM (3 = desliga a GPU ociosa)"
      echo "nvidia-drm modeset:             ${MODESET:-indefinido}"
      echo "nvidia-powerd (Dynamic Boost):  ${POWERD:-ausente}"
      echo "Estado de energia (runtime PM): $(ler /sys/bus/pci/devices/0000:01:00.0/power/runtime_status)"
    } | bloco "Parâmetros do driver NVIDIA"

    if [[ "$SUSP" == enabled && "$PRESERVE" == 0 ]]; then
      info "NVIDIA suspensão" "Serviços de suspensão ativos mas PreserveVideoMemoryAllocations=0. Se a tela ficar preta ao acordar, ativar =1"
    fi
    # Incidente 2026-12-01: com driver < 580, modeset=1 neste notebook causou quedas (Oops)
    # em rm_acpi_notify e congelamento total. Ver docs/historico/2026-12-01-congelamento-nvidia-modeset.md
    if [[ "$MODESET" == Y* ]] && (( ${NV_VER%%.*} < 580 )); then
      falha "NVIDIA modeset" "nvidia-drm modeset=1 com driver ${NV_VER%%.*}: causou congelamentos neste notebook. Remover de /etc/modprobe.d/ e do GRUB"
    elif [[ "$SESSAO" == wayland && "$MODESET" != Y* ]]; then
      falha "NVIDIA modeset" "Sessão Wayland exige modeset=1, que congela este notebook com driver 550: use sessão X11 (GNOME em Xorg)"
    else
      ok "NVIDIA modeset" "modeset desligado com sessão X11 (configuração estável para driver 550)"
    fi
    info "NVIDIA GSP" "Firmware GSP: $GSP. Se houver engasgos visuais, testar NVreg_EnableGpuFirmware=0"
    if [[ "$POWERD" != active ]]; then
      if dpkg -s nvidia-powerd >/dev/null 2>&1; then
        aviso "NVIDIA Dynamic Boost" "nvidia-powerd instalado mas inativo: systemctl enable --now nvidia-powerd"
      else
        info "NVIDIA Dynamic Boost" "nvidia-powerd não instalado: GPU limitada a $(nvidia-smi --query-gpu=power.default_limit --format=csv,noheader 2>/dev/null) (máx. $(nvidia-smi --query-gpu=power.max_limit --format=csv,noheader 2>/dev/null)). Opcional p/ jogos"
      fi
    fi
  fi

  # --- Monitores
  {
    for c in /sys/class/drm/card*-*; do
      [[ -f "$c/status" ]] || continue
      drv=$(basename "$(readlink -f "$(readlink -f "$c")/../device/driver")" 2>/dev/null)
      echo "$(basename "$c") [$drv]: $(ler "$c/status")"
    done
  } | bloco "Saídas de vídeo (kernel)"
  N_DRM=$(grep -lx connected /sys/class/drm/card*-*/status 2>/dev/null | wc -l)

  if [[ "$SESSAO" == x11 ]] && tem xrandr && xrandr --query >/dev/null 2>&1; then
    { xrandr --listproviders; echo; xrandr --query | grep -E ' (dis)?connected'; } | bloco "Monitores no X11 (xrandr)"
    N_X=$(xrandr --query | grep -c ' connected')
    if (( N_DRM > N_X )); then
      falha "Monitores" "$N_DRM monitor(es) conectados no cabo, só $N_X ativo(s) no X. Rodar: xrandr --setprovideroutputsource NVIDIA-G0 modesetting && xrandr --auto"
    else
      ok "Monitores" "$N_X monitor(es) ativo(s): $(xrandr --query | awk '/ connected/{print $1}' | paste -sd' ')"
    fi
    # PRIME reverso: HDMI ligado na NVIDIA precisa ser religado a cada login
    if xrandr --listproviders | grep -q 'NVIDIA-G0'; then
      if grep -qs 'setprovideroutputsource NVIDIA-G0' ~/.config/autostart/*.desktop; then
        ok "PRIME reverso" "Autostart do HDMI da NVIDIA configurado"
      else
        aviso "PRIME reverso" "Sem autostart: o HDMI (ligado na NVIDIA) não volta após reboot. Ver config/nvidia-hdmi.desktop"
      fi
    fi
  else
    info "Monitores" "$N_DRM monitor(es) conectado(s) (sessão $SESSAO: xrandr não verificado)"
  fi

  # ================================================================ ÁUDIO
  secao "Áudio"
  ler /proc/asound/cards | bloco "Placas de som (ALSA)"
  N_SOM=$(grep -c '^ *[0-9]' /proc/asound/cards 2>/dev/null || echo 0)
  if (( N_SOM == 0 )); then
    falha "Áudio" "Nenhuma placa de som detectada"
  else
    SAIDA_PAD=""
    if tem wpctl; then
      SAIDA_PAD=$(wpctl inspect @DEFAULT_AUDIO_SINK@ 2>/dev/null | awk -F'"' '/node.description/{print $2; exit}')
      wpctl status 2>/dev/null | sed -n '/^Audio/,/^Video/p' | grep -E 'Sinks|Sources|\*' | bloco "PipeWire (saída/entrada padrão marcadas com *)"
    fi
    ok "Áudio" "$N_SOM placa(s); saída padrão: ${SAIDA_PAD:-?}"
  fi

  # ================================================================ REDE
  secao "Rede"
  if tem nmcli; then
    nmcli -t -f DEVICE,TYPE,STATE device | grep -v '^lo:' | bloco "Interfaces"
    WIFI=$(nmcli -t -f ACTIVE,SSID,FREQ,SIGNAL dev wifi 2>/dev/null | grep '^yes:' | head -1 || true)
    if [[ -n "$WIFI" ]]; then
      FREQ=$(cut -d: -f3 <<<"$WIFI" | tr -dc '0-9'); SINAL=$(cut -d: -f4 <<<"$WIFI")
      BANDA=$( (( FREQ >= 5000 )) && echo "5/6 GHz" || echo "2.4 GHz")
      if (( SINAL < 40 )); then
        aviso "Wi-Fi" "Conectado em $BANDA com sinal fraco ($SINAL%)"
      else
        ok "Wi-Fi" "Conectado em $BANDA, sinal $SINAL%"
      fi
      [[ "$BANDA" == "2.4 GHz" ]] && info "Wi-Fi 2.4 GHz" "Mesma faixa de receptores sem fio e Bluetooth: pode causar lag em teclado/mouse"
    else
      info "Wi-Fi" "Sem conexão Wi-Fi ativa"
    fi
  fi
  for r in /sys/class/rfkill/rfkill*; do
    [[ -d "$r" ]] || continue
    [[ "$(ler "$r/hard")" == 1 ]] && aviso "Rádio" "$(ler "$r/type") bloqueado por chave física/BIOS (hard block)"
  done

  # ================================================================ BLUETOOTH
  if [[ -d /sys/class/bluetooth/hci0 ]]; then
    BT_ON=$(bluetoothctl show 2>/dev/null | awk '/Powered:/{print $2}')
    BT_DEV=$(bluetoothctl devices Connected 2>/dev/null | cut -d' ' -f3- | paste -sd',' || true)
    if [[ "$BT_ON" == yes ]]; then
      ok "Bluetooth" "Ligado$( [[ -n "$BT_DEV" ]] && echo "; conectados: $BT_DEV" || echo ", nenhum dispositivo conectado")"
    else
      info "Bluetooth" "Adaptador presente, desligado"
    fi
  elif lsusb 2>/dev/null | grep -qi bluetooth; then
    falha "Bluetooth" "Adaptador USB presente mas hci0 não existe (driver/firmware)"
  fi

  # ================================================================ CÂMERA
  N_CAM=$(for v in /sys/class/video4linux/video*; do ler "$v/name"; done 2>/dev/null | sort -u | grep -c . || true)
  if lsusb 2>/dev/null | grep -qiE 'webcam|camera'; then
    if (( N_CAM > 0 )); then
      ok "Webcam" "$(for v in /sys/class/video4linux/video*; do ler "$v/name"; done | sort -u | head -1 | cut -d: -f1) (uvcvideo)"
    else
      falha "Webcam" "Câmera USB presente mas sem /dev/video*"
    fi
  fi

  # ================================================================ ENTRADA
  secao "Entrada"
  grep -E '^N: Name=' /proc/bus/input/devices | sed 's/^N: Name=//; s/"//g' \
    | grep -viE 'HDMI|pcm=|Headphone|Video Bus|PC Speaker' | bloco "Dispositivos de entrada"
  grep -qiE 'touchpad' /proc/bus/input/devices && ok "Touchpad" "$(grep -oiE 'Name=".*touchpad"' /proc/bus/input/devices | head -1 | cut -d'"' -f2)"
  # Periféricos Logitech/HID++ sem fio: nível de bateria
  for b in /sys/class/power_supply/hidpp_battery_*; do
    [[ -d "$b" ]] || continue
    NOME=$(ler "$b/model_name" | xargs); NIVEL=$(ler "$b/capacity_level"); CAP=$(ler "$b/capacity")
    case "$NIVEL" in
      Low|Critical) aviso "Bateria $NOME" "Nível $NIVEL: troque a pilha (causa nº 1 de lag em teclado/mouse sem fio)" ;;
      *) ok "Bateria $NOME" "Nível ${CAP:+$CAP% }${NIVEL:-?}" ;;
    esac
  done

  # ================================================================ ENERGIA
  secao "Energia e temperatura"
  for B in /sys/class/power_supply/BAT*; do
    [[ -d "$B" ]] || continue
    CHEIA=$(ler "$B/energy_full" || ler "$B/charge_full"); PROJ=$(ler "$B/energy_full_design" || ler "$B/charge_full_design")
    [[ -z "$CHEIA" ]] && CHEIA=$(ler "$B/charge_full"); [[ -z "$PROJ" ]] && PROJ=$(ler "$B/charge_full_design")
    CICLOS=$(ler "$B/cycle_count")
    {
      echo "Status:       $(ler "$B/status") · carga $(ler "$B/capacity")%"
      echo "Tomada:       $(grep -qs 1 /sys/class/power_supply/A*/online && echo sim || echo não)"
      echo "Ciclos:       ${CICLOS:-?}"
      echo "Perfil:       $(ler /sys/firmware/acpi/platform_profile) · governor $(ler /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor)"
    } | bloco "Bateria ($(basename "$B"))"
    if [[ -n "$CHEIA" && -n "$PROJ" && "$PROJ" -gt 0 ]]; then
      SAUDE=$(( CHEIA * 100 / PROJ ))
      if (( SAUDE < 60 )); then aviso "Bateria" "Saúde ${SAUDE}% da capacidade original (${CICLOS:-?} ciclos): considere trocar"
      elif (( SAUDE < 80 )); then info "Bateria" "Saúde ${SAUDE}% da capacidade original (${CICLOS:-?} ciclos): desgaste normal"
      else ok "Bateria" "Saúde ${SAUDE}% (${CICLOS:-?} ciclos)"; fi
    fi
  done

  # Temperaturas e ventoinhas (hwmon)
  {
    for h in /sys/class/hwmon/hwmon*; do
      n=$(ler "$h/name")
      for t in "$h"/temp*_input; do
        [[ -f "$t" ]] || continue
        l=$(ler "${t%_input}_label"); echo "$n ${l:-$(basename "$t")}: $(( $(ler "$t") / 1000 ))°C"
      done
      for f in "$h"/fan*_input; do [[ -f "$f" ]] && echo "$n $(basename "$f" _input): $(ler "$f") RPM"; done
    done | sort -u
  } | bloco "Sensores"
  TMAX=0; TNOME=""
  for t in /sys/class/hwmon/hwmon*/temp*_input; do
    v=$(( $(ler "$t" || echo 0) / 1000 ))
    (( v > TMAX && v < 127 )) && { TMAX=$v; TNOME="$(ler "$(dirname "$t")/name")"; }
  done
  if (( TMAX >= 95 )); then falha "Temperatura" "${TMAX}°C em $TNOME: risco de throttling. Limpar ventoinhas/pasta térmica"
  elif (( TMAX >= 85 )); then aviso "Temperatura" "${TMAX}°C em $TNOME (alto em repouso)"
  else ok "Temperatura" "Máxima ${TMAX}°C ($TNOME)"; fi
  if ls /sys/class/hwmon/hwmon*/fan*_input >/dev/null 2>&1; then
    N_FAN=$(cat /sys/class/hwmon/hwmon*/fan*_input 2>/dev/null | wc -l)
    info "Ventoinhas" "$N_FAN leitura(s) de ventoinha: $(cat /sys/class/hwmon/hwmon*/fan*_input 2>/dev/null | sort -u | paste -sd'/' ) RPM"
  fi

  # ================================================================ ARMAZENAMENTO
  secao "Armazenamento"
  lsblk -d -o NAME,TRAN,MODEL,SIZE,ROTA 2>/dev/null | grep -v '^loop\|^zram' | bloco "Discos"
  for n in /sys/class/nvme/nvme*; do
    [[ -d "$n" ]] || continue
    T=$(cat "$n"/hwmon*/temp1_input 2>/dev/null || cat "$n"/device/hwmon/hwmon*/temp1_input 2>/dev/null || true)
    ok "SSD $(ler "$n/model" | xargs)" "Firmware $(ler "$n/firmware_rev" | xargs)${T:+, ${T%???}°C}"
  done
  if ! tem smartctl; then
    info "SMART" "smartmontools não instalado: saúde dos discos (desgaste/setores) não verificada"
  fi
  USO=$(df --output=pcent / | tail -1 | tr -dc '0-9')
  if (( USO > 90 )); then falha "Disco" "/ com ${USO}% de uso"; else ok "Disco" "/ com ${USO}% de uso"; fi

  # ================================================================ SECURE BOOT / DKMS
  secao "Secure Boot e módulos"
  if tem mokutil; then
    SB=$(mokutil --sb-state 2>&1 | head -1)
    MOK_TESTE=""
    [[ -f /var/lib/dkms/mok.pub ]] && MOK_TESTE=$(mokutil --test-key /var/lib/dkms/mok.pub 2>/dev/null || true)
    MOK_PENDENTE=0
    compgen -G '/sys/firmware/efi/efivars/MokNew-*' >/dev/null && MOK_PENDENTE=1
    {
      echo "$SB"
      if [[ -f /var/lib/dkms/mok.pub ]]; then
        echo "Chave DKMS: $(tail -1 <<<"$MOK_TESTE")"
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
    if [[ -n "$DK" ]] && ! grep -q "$KERNEL.*installed" <<<"$DK"; then
      falha "DKMS" "Nenhum módulo instalado para o kernel em uso ($KERNEL)"
    elif [[ -n "$DK" ]]; then
      ok "DKMS" "Módulos instalados para $KERNEL"
    fi
    if [[ -n "$DK" ]] && ! dpkg -s "linux-headers-$KERNEL" >/dev/null 2>&1; then
      falha "Headers" "linux-headers-$KERNEL ausente: DKMS não compila"
    fi
  fi

  # ================================================================ PACOTES E FIRMWARE
  secao "Pacotes e firmware"
  FONTES=$(grep -rhs '^deb \|^Components:' /etc/apt/sources.list /etc/apt/sources.list.d/ | grep -E 'debian|Components' || true)
  if grep -q 'non-free-firmware' <<<"$FONTES"; then
    ok "Repositórios" "non-free-firmware habilitado"
  else
    falha "Repositórios" "non-free-firmware ausente: firmwares não recebem atualização"
  fi

  CACHE=$(find /var/lib/apt/lists -maxdepth 1 -name '*InRelease' -printf '%T@\n' 2>/dev/null | sort -n | tail -1)
  IDADE_DIAS=$(( ( $(date +%s) - ${CACHE%.*} ) / 86400 ))
  PEND=$(apt list --upgradable 2>/dev/null | grep -v '^Listing\|^Listando' || true)
  N_PEND=$(grep -c . <<<"$PEND" || true)
  { echo "Cache do apt: $IDADE_DIAS dia(s)"; echo "${PEND:-(nenhum pacote pendente)}"; } | bloco "Atualizações de pacotes"
  if (( N_PEND > 0 )); then
    aviso "Pacotes" "$N_PEND pacote(s) para atualizar"
  elif (( IDADE_DIAS > 7 )); then
    aviso "Pacotes" "Cache do apt com $IDADE_DIAS dias: resultado pode estar desatualizado"
  else
    ok "Pacotes" "Nenhuma atualização pendente (cache de $IDADE_DIAS dia(s))"
  fi

  dpkg -l 'firmware-*' 'intel-microcode' 'amd64-microcode' 'nvidia-driver' 'nvidia-kernel-dkms' 'nvidia-open-kernel-dkms' 2>/dev/null \
    | awk '/^ii/{print $2, $3}' | bloco "Pacotes de firmware e driver"

  N_KERNELS=$(dpkg -l 'linux-image-[0-9]*' 2>/dev/null | grep -c '^ii' || true)
  (( N_KERNELS > 2 )) && aviso "Kernels" "$N_KERNELS kernels instalados: considere apt autoremove"

  if tem fwupdmgr; then
    # Sem números de série no relatório.
    fwupdmgr get-devices --no-unreported-check 2>/dev/null \
      | grep -E '^[├└│ ]*[├└]─|Versão atual|Current version' \
      | bloco "Dispositivos de firmware (fwupd)"
    FW_JSON=$(fwupdmgr get-updates --json 2>/dev/null || echo '{}')
    N_FW=$(jq '[.Devices[]? | select((.Releases // []) | length > 0)] | length' <<<"$FW_JSON" 2>/dev/null || echo 0)
    if (( N_FW > 0 )); then
      jq -r '.Devices[] | select((.Releases // []) | length > 0) | "\(.Name): \(.Version) -> \(.Releases[0].Version)"' <<<"$FW_JSON" \
        | bloco "Atualizações de firmware disponíveis"
      aviso "Firmware" "$N_FW dispositivo(s) com firmware novo (rode /atualizar com --firmware)"
    else
      ok "Firmware" "BIOS/SSD/demais sem atualização no LVFS (metadados locais)"
    fi
  fi

  # ================================================================ LOGS
  secao "Logs"

  # --- Estabilidade do kernel. /proc/sys/kernel/tainted é legível sem root:
  #     bit 7 (D) = houve Oops/queda · bit 9 (W) = WARNING · bit 14 (L) = soft lockup
  TAINT=$(ler /proc/sys/kernel/tainted); TAINT=${TAINT:-0}
  {
    echo "tainted = $TAINT"
    (( TAINT & 128 ))   && echo "  D: houve queda (Oops) neste boot"
    (( TAINT & 16384 )) && echo "  L: houve soft lockup neste boot"
    (( TAINT & 512 ))   && echo "  W: houve WARNING do kernel neste boot"
    (( TAINT & 1 ))     && echo "  P: módulo proprietário carregado (normal com driver NVIDIA)"
  } | bloco "Estado do kernel (taint)"
  if (( TAINT & (128 | 16384) )); then
    falha "Estabilidade" "O kernel já caiu neste boot (Oops/soft lockup): risco de congelamento. Salve o trabalho e reinicie; ver log"
  fi

  if journalctl -k -b -n 1 --no-pager -q 2>/dev/null | grep -q .; then
    # Quedas e travamentos no boot atual e no anterior
    PADRAO='Oops|BUG:|soft lockup|hard LOCKUP|rcu_sched self-detected stall|rm_acpi_notify|NVRM: Xid|GPU has fallen off'
    for B in 0 -1; do
      QUEDAS=$(journalctl -b "$B" -k --no-pager -q 2>/dev/null | grep -E "$PADRAO" | head -15 || true)
      [[ -z "$QUEDAS" ]] && continue
      ROTULO=$( [[ $B == 0 ]] && echo "boot atual" || echo "boot anterior")
      bloco "Quedas/travamentos no $ROTULO" <<<"$QUEDAS"
      MOTIVO=$(grep -qE 'nvidia|NVRM|rm_acpi_notify' <<<"$QUEDAS" && echo " envolvendo o driver NVIDIA" || true)
      falha "Quedas do kernel" "$(grep -cE 'Oops|BUG:|soft lockup|LOCKUP' <<<"$QUEDAS") queda(s)/travamento(s) no $ROTULO$MOTIVO (ver detalhes)"
    done
    # O boot anterior terminou com desligamento normal?
    if journalctl --list-boots --no-pager -q 2>/dev/null | grep -qE '^ *-1 '; then
      if ! journalctl -b -1 -n 30 --no-pager -q 2>/dev/null | grep -qE 'systemd-shutdown|Journal stopped|Reached target.*(Power-Off|Reboot|Shutdown)'; then
        aviso "Último desligamento" "O boot anterior não terminou normalmente (travamento ou desligamento forçado)"
      fi
    fi


    # Mensagens conhecidas e inofensivas (não contam como erro):
    #  iwl-debug-yoyo.bin  firmware OPCIONAL de depuração do Wi-Fi Intel, nunca empacotado
    #  hidpp ... 0x08      periférico Logitech dormindo ao ser consultado
    #  linha vazia         continuação de mensagem multi-linha
    INOFENSIVOS='iwl-debug-yoyo|hidpp_root_get_protocol_version: received protocol error 0x08|kernel: *$'
    ERROS=$(journalctl -b -k -p err --no-pager -q 2>/dev/null | grep -vE "$INOFENSIVOS" | tail -20 || true)
    FWFAIL=$(journalctl -b -k --no-pager -q 2>/dev/null | grep -iE 'Direct firmware load .* failed|firmware: failed' \
      | grep -vE "$INOFENSIVOS" | sort -u -k6 | tail -10 || true)
    [[ -n "$ERROS" ]] && bloco "Erros do kernel neste boot" <<<"$ERROS"
    if [[ -n "$FWFAIL" ]]; then
      bloco "Firmware que falhou ao carregar" <<<"$FWFAIL"
      falha "Firmware ausente" "$(wc -l <<<"$FWFAIL") arquivo(s) de firmware não carregaram (ver detalhes)"
    fi
    if [[ -n "$ERROS" ]]; then
      aviso "Log do kernel" "$(wc -l <<<"$ERROS") erro(s) neste boot (ver detalhes)"
    else
      ok "Log do kernel" "Sem erros neste boot"
    fi
  else
    aviso "Log do kernel" "Sem permissão para ler os logs do kernel: rode 'sudo usermod -aG adm $USER' e refaça o login"
  fi

  FALHOS=$(systemctl --failed --no-legend --plain 2>/dev/null | awk '{print $1}' | paste -sd' ')
  FALHOS_U=$(systemctl --user --failed --no-legend --plain 2>/dev/null | awk '{print $1}' | paste -sd' ')
  if [[ -n "$FALHOS$FALHOS_U" ]]; then
    aviso "systemd" "Unidades com falha: $FALHOS $FALHOS_U"
  else
    ok "systemd" "Nenhuma unidade com falha"
  fi
} > "$DETALHES"

if (( FALHAS > 0 )); then STATUS="❌ FALHAS: $FALHAS · avisos: $AVISOS"; COD=2
elif (( AVISOS > 0 )); then STATUS="⚠️ AVISOS: $AVISOS"; COD=1
else STATUS="✅ Tudo em dia"; COD=0; fi

relatorio() {
  echo "# Autoanálise — $(date '+%Y-%m-%d %H:%M')"
  echo
  echo "**Status:** $STATUS"
  echo
  echo "Legenda: ✅ ok · ℹ️ informação (não conta como problema) · ⚠️ aviso · ❌ falha"
  echo
  echo "| | Item | Resultado |"
  echo "|---|---|---|"
  printf '%s\n' "${RESUMO[@]}"
  echo
  echo "# Detalhes"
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

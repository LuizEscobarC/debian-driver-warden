# RTX 3050 Laptop + Debian 13: problemas e soluções da comunidade

Pesquisa feita em 2026-12-01 (fóruns NVIDIA, wiki Debian, ArchWiki, comunidade Dell, GitHub).
Quase tudo é relato de usuários, não documentação oficial: teste antes de aplicar.

Estado desta máquina na data: Debian 13.8, kernel 6.12.118, `nvidia-driver` 550.163.01 (proprietário),
sessão X11/GNOME, Secure Boot ativo.

## 1. Kernel do backports quebra o driver 550 — CRÍTICO

Kernel 6.16+ exige driver 580+, porque o DKMS do 550 não compila. Quem instala o kernel do
`trixie-backports` mantendo o driver padrão fica sem driver.

- **Regra:** fique no kernel 6.12 do trixie enquanto usar o driver 550. O `guarda.sh` bloqueia isso.
- Fonte: [NVIDIA forum: kernel 6.17 Debian Trixie](https://forums.developer.nvidia.com/t/nvidia-driver-compatibility-with-linux-kernel-6-17-debian-trixie/354354)

## 2. HDMI ligado na GPU NVIDIA (PRIME reverso)

No Dell G15 a porta HDMI sai da NVIDIA. Com a tela principal na Intel (modesetting), as saídas da
NVIDIA precisam ser ligadas ao X a cada login:

```
xrandr --setprovideroutputsource NVIDIA-G0 modesetting && xrandr --auto
```

- Versionado em `config/nvidia-hdmi.desktop`. Instale com `cp config/nvidia-hdmi.desktop ~/.config/autostart/`.
- Se o monitor **apagar** com esse comando (há relatos), a alternativa é `sudo nvidia-xconfig --prime`:
  a NVIDIA desenha tudo e gasta mais bateria.
- No Wayland é preciso `nvidia-drm modeset=1`. **Nesta máquina, com o driver 550, o modeset=1 causou
  congelamentos** (Oops em `rm_acpi_notify`). Por isso ele foi removido e a sessão fica em X11.
  Ver `docs/historico/2026-12-01-congelamento-nvidia-modeset.md`.
- Fontes: [README NVIDIA (RandR 1.4)](https://download.nvidia.com/XFree86/Linux-x86_64/595.84/README/randr14.html),
  [Debian Wiki: NVIDIA Optimus](https://wiki.debian.org/NVIDIA%20Optimus),
  [reverse PRIME](https://forums.developer.nvidia.com/t/the-all-new-outputsink-feature-aka-reverse-prime/129828)

## 3. Tela preta ao voltar da suspensão (550.163.01 + Debian 13 + X11)

Relato com exatamente este driver. Nesta máquina os serviços `nvidia-suspend/resume/hibernate`
estão ativos, mas `PreserveVideoMemoryAllocations=0`.

- **Se acontecer:** crie `/etc/modprobe.d/nvidia-pm.conf` com
  `options nvidia NVreg_PreserveVideoMemoryAllocations=1`, depois rode `update-initramfs -u` e reinicie.
- A comunidade se divide: para alguns, `=0` é o que resolve. Só mude se houver sintoma.
- Fonte: [Monitor doesn't wake after suspend, 550.163.01 Debian 13](https://forums.developer.nvidia.com/t/monitor-doesnt-wake-after-suspend-driver-550-163-01-on-debian-13-with-x11/346248)

## 4. Engasgos/lag visual com o firmware GSP

Relatos em RTX 30xx de engasgos no desktop com o GSP ligado.

- **Se acontecer:** `options nvidia NVreg_EnableGpuFirmware=0`. Só funciona com o módulo **proprietário**;
  no módulo aberto o GSP é obrigatório.
- Fontes: [open-gpu-kernel-modules #777](https://github.com/NVIDIA/open-gpu-kernel-modules/issues/777),
  [KDE lag on 555](https://forums.developer.nvidia.com/t/major-kde-plasma-desktop-frameskip-lag-issues-on-driver-555/293606/1),
  [nvidia-tweaks](https://github.com/ventureoo/nvidia-tweaks)

## 5. Dell G15 5530: potência da GPU cai para 30 W

O sensor de movimento Intel ISS (`intel_ish_ipc`) faz o firmware derrubar a GPU de 95 W para 30 W
quando o notebook é movido. Os jogos caem para cerca de 30 FPS e o `nvidia-smi -pl` não resolve.

- Fonte: [GitHub issue](https://github.com/CyberMXSP/DELL-G15---Throttled-Profile-Manager-Linux-/issues/1)
- Relacionado: `nvidia-powerd` (Dynamic Boost, até 95 W) está no repositório, mas não vem instalado.

## 6. Outros

- **Ventoinhas, iluminação e modos de desempenho:** `alienware-wmi`/`dell-smm` no kernel. Ferramenta `awcc`
  ([ArchWiki G15 5530](https://wiki.archlinux.org/title/Dell_G15_5530)).
- **Módulo aberto** (`nvidia-open-kernel-dkms`): recomendado para RTX 30xx, mas sem vantagem prática aqui
  e sem a opção de desligar o GSP ([Debian Wiki](https://wiki.debian.org/NvidiaGraphicsDrivers)).
- **Segurança:** as correções de CVE do driver saem pelo `trixie-security`
  ([guia](https://www.progressiverobot.com/2026/04/01/debian-13-nvidia-open-gpu-kernel-modules-vulnerability-patch-remediation/)).
- **Lag de teclado/mouse sem fio (receptor Logitech):** primeiro pilha, depois interferência em 2.4 GHz
  (Wi-Fi 2.4 GHz, Bluetooth, portas USB 3) e por fim o autosuspend do USB. A `/analisar` verifica os três.

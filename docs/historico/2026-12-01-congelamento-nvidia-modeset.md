# 2026-12-01 — Congelamento: Oops do driver NVIDIA em eventos ACPI (modeset=1)

## Sintoma

O notebook congelou por completo (tela parada, sem resposta) e precisou ser desligado no botão.

## Diagnóstico

O usuário não estava no grupo `adm`, então os logs do kernel foram lidos com `pkexec journalctl -b -1 -k`.

Sequência no boot que congelou:

| Hora | Evento |
|---|---|
| 13:22 | 3 `WARNING` em `nv_drm_revoke_modeset_permission [nvidia_drm]` ao iniciar o Xorg (repetem a cada login) |
| 14:33:18 | `BUG: unable to handle page fault` → **Oops** em `rm_acpi_notify [nvidia]`, workqueue `kacpi_notify` |
| 14:36:58 | `watchdog: BUG: soft lockup - CPU#13 stuck for 23s` |
| 14:37 → 14:38 | lockups crescentes (49 s, 75 s, 101 s, 127 s) até o congelamento total |

Causa direta: o driver 550.163.01 quebra ao tratar avisos ACPI do firmware Dell, provavelmente
mudanças no limite de potência da GPU. A memória do kernel fica corrompida e os núcleos travam um a um.

## Correlação

| Boot | `modeset=1` | Oops ACPI | WARNING nvidia-drm | soft lockup |
|---|---|---|---|---|
| 12:52, 12:55 | não | 0 | 0 | 0 |
| *13:11:42: criado `/etc/modprobe.d/nvidia-drm-modeset.conf`* | | | | |
| 13:12 | sim | 4 | 29 | 0 |
| 13:23 (congelou) | sim | 5 | 62 | 5 |
| 14:39 | sim | 2 (aos 30 s de boot) | 29 | 0 |
| *arquivo removido + `update-initramfs -u`* | | | | |
| 14:50, 14:51 | não | 0 | 0 | 0 |

O `modeset=1` tinha sido sugerido por outra sessão para o HDMI. Mais tarde a mesma sessão concluiu que ele
não era necessário: o HDMI funciona via `xrandr --setprovideroutputsource` (PRIME reverso).

## Correção

```bash
sudo mv /etc/modprobe.d/nvidia-drm-modeset.conf /root/nvidia-drm-modeset.conf.bak
sudo update-initramfs -u
sudo reboot
```

## Prevenção (governança)

- `CLAUDE.md` regra 10: não ativar `nvidia-drm modeset=1` com driver < 580; usar sessão X11.
- `guarda.sh` bloqueia gravar `nvidia-drm modeset=1` (modprobe ou GRUB).
- `analise.sh`:
  - ❌ se o modeset estiver configurado com driver < 580;
  - ❌ se `/proc/sys/kernel/tainted` indicar Oops (D) ou soft lockup (L), o que funciona sem root;
  - ❌ para Oops/lockup/`rm_acpi_notify`/Xid no journal do boot atual ou do anterior;
  - ⚠️ se o boot anterior não terminou com desligamento normal.
- Usuário adicionado ao grupo `adm`, para ler os logs sem root.

## Pendente

Confirmar estabilidade após algumas horas de uso, mexendo o notebook e conectando/desconectando o carregador.
Se o Oops voltar sem modeset, as próximas opções são `nvidia-powerd` (assume os eventos de potência) e o
driver 580+, que exige outro kernel.

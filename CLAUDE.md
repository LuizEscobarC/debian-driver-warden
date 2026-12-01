# Governança de drivers e firmware — Debian 13 (trixie)

Este repositório governa como o Claude Code analisa e atualiza drivers, firmware e pacotes desta
máquina. Responda sempre em **português**.

## Máquina-alvo

- Dell G15 5530 · Intel i7-13650HX · Intel UHD (i915) + NVIDIA RTX 3050 6GB Laptop (híbrido/PRIME)
- Wi-Fi Intel (iwlwifi) · Ethernet Realtek (r8169) · Áudio Intel SOF
- **Secure Boot ATIVO**: todo módulo DKMS precisa estar assinado com a chave em `/var/lib/dkms/mok.pub`,
  registrada no MOK.

## Fluxo obrigatório

| Pedido do usuário | Fazer |
|---|---|
| analisar, verificar, checar | skill `/analisar` (só leitura) |
| atualizar drivers/sistema/firmware | skill `/atualizar` (simulação → confirmação → aplicar → reboot → `/analisar`) |

## Regras

1. **Simule antes de aplicar.** `scripts/atualizar.sh` sem flags é sempre o primeiro passo.
2. **Root só via scripts do repo** (`scripts/atualizar.sh --aplicar`), que usam `pkexec`. O usuário
   digita a senha na janela gráfica. O `!` do Claude Code **não tem TTY**, então `! sudo -v` não funciona.
3. **Firmware (BIOS/SSD/EC)** só com autorização explícita e separada, e só na tomada
   (`--aplicar --firmware`). Nunca grave firmware direto com `fwupdmgr`.
4. **Nunca** desligue o Secure Boot nem a validação do shim (`mokutil --disable-validation`) para
   "resolver" um driver. A solução é assinar e registrar a chave.
5. **Nunca** leia, copie ou commite chaves privadas (`/var/lib/dkms/mok.key`).
6. Só declare sucesso depois de verificar (`/analisar` com status ✅ ou `nvidia-smi` funcionando).
7. Relatórios e históricos **sem números de série**, e-mails ou hostname. `relatorios/` não vai
   para o git.
8. Use só repositórios oficiais do Debian para drivers. Nada de `.run` da NVIDIA, PPAs ou `curl | sh`.
9. **Não instale kernel do `trixie-backports`** enquanto o driver NVIDIA for < 580: kernel 6.16+ não
   compila o driver 550. O `guarda.sh` bloqueia isso.
10. **Não ative `nvidia-drm modeset=1`** (nem em `/etc/modprobe.d/` nem no GRUB) com driver < 580.
    Neste notebook isso derrubou o driver em eventos ACPI e **congelou o sistema** (2026-12-01).
    Consequência: use sessão **X11**. O Wayland exige modeset. O `guarda.sh` bloqueia isso.
11. Ajustes de módulo (`PreserveVideoMemoryAllocations`, `EnableGpuFirmware`, `nvidia-powerd`) **só com
    sintoma**. Os itens ℹ️ do relatório não são problemas. Consulte `docs/comunidade-rtx3050-debian13.md`.

Os hooks em `.claude/hooks/` bloqueiam os comandos perigosos (`guarda.sh`) e registram todo comando
Bash em `.claude/logs/auditoria.jsonl` (`auditoria.sh`).

## Problemas conhecidos (lições aprendidas)

Os problemas relatados pela comunidade para esta GPU no Debian 13, com fontes, estão em
`docs/comunidade-rtx3050-debian13.md`. Leia esse arquivo antes de diagnosticar vídeo, HDMI,
suspensão ou desempenho da GPU.

- **Notebook congela (tela parada, sem resposta, só desliga no botão):** procure no log do kernel o
  `Oops` em `rm_acpi_notify [nvidia]` seguido de `soft lockup`. A causa foi `nvidia-drm modeset=1` com o
  driver 550. A correção é remover o arquivo de `/etc/modprobe.d/`, rodar `update-initramfs -u` e
  reiniciar. Ver `docs/historico/2026-12-01-congelamento-nvidia-modeset.md`. A `/analisar` detecta quedas
  pelo `/proc/sys/kernel/tainted` (sem root) e pelo journal (grupo `adm`).
- **Ler logs como root:** o `pkexec` funciona (abre janela de senha). Para o boot que travou, use
  `journalctl -b -1 -k`. O usuário está no grupo `adm` desde 2026-12-01 (vale após novo login).
- **Teste de grupo com `grep adm`** casa com `lpadmin`. Use `id -nG | tr ' ' '\n' | grep -x adm`.
- **HDMI não reconhecido:** a porta HDMI do G15 sai da NVIDIA. No X11, rode
  `xrandr --setprovideroutputsource NVIDIA-G0 modesetting && xrandr --auto`. Para valer em todo login, copie
  `config/nvidia-hdmi.desktop` para `~/.config/autostart/`. A `/analisar` detecta monitor no cabo sem imagem.
  Isso **não** depende de `modeset=1`.
- **O usuário não lê os logs do kernel** (não está no grupo `adm`): o `journalctl -k` volta vazio, e isso
  parecia "sem erros". A `/analisar` agora avisa. A correção é `sudo usermod -aG adm $USER` e novo login.
- **Driver NVIDIA não carrega após instalar, e `mokutil --test-key` diz "not enrolled":** a tela azul
  do MokManager passou sozinha (timeout de cerca de 10 s) ou foi escolhido "Continue boot". A pendência
  é consumida mesmo assim. Solução: importar a chave de novo e rodar `mokutil --timeout -1`, para a
  tela esperar o usuário. O `atualizar.sh` já faz isso. (Ocorrido em 2026-12-01.)
- **Com `set -o pipefail`, `mokutil --test-key | grep` falha mesmo com a chave registrada**, porque o
  mokutil sai com código ≠ 0. Capture a saída em variável e teste a string.
- `mokutil --list-new` não mostra nada sem root. Para saber se há registro pendente, confira se
  existe `/sys/firmware/efi/efivars/MokNew-*`.
- Após trocar de nouveau para nvidia, o nouveau fica em blacklist. Se o módulo nvidia não carregar,
  a placa fica **sem driver** (a tela continua pela Intel).
- Na mensagem "Failed to access kernel trusted keyring" do `mokutil --test-key`, o que importa
  é a última linha.

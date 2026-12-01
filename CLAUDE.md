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

Os hooks em `.claude/hooks/` bloqueiam os comandos perigosos (`guarda.sh`) e registram todo comando
Bash em `.claude/logs/auditoria.jsonl` (`auditoria.sh`).

## Problemas conhecidos (lições aprendidas)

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

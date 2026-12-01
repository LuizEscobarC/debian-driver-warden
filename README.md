# governanca-debian

Governança para o **Claude Code** analisar e atualizar drivers, firmware e pacotes de um
Debian 13 (trixie), com regras, guardas e trilha de auditoria. Inclui o caso de uma GPU NVIDIA
com **Secure Boot ativo**.

Testado em um Dell G15 5530 (i7-13650HX, Intel UHD + RTX 3050).

## O que tem aqui

```
CLAUDE.md                        regras, fluxo obrigatório e lições aprendidas
.claude/
  settings.json                  permissões (allow / ask / deny) + hooks
  hooks/guarda.sh                PreToolUse: bloqueia dd, mkfs, efibootmgr, desligar Secure Boot...
  hooks/auditoria.sh             PostToolUse: registra cada comando em .claude/logs/auditoria.jsonl
  skills/analisar/SKILL.md       /analisar  → autoanálise somente leitura
  skills/atualizar/SKILL.md      /atualizar → simulação → confirmação → aplicação → verificação
scripts/
  analise.sh                     relatório Markdown; sai com 0 (ok), 1 (avisos) ou 2 (falhas)
  atualizar.sh                   simula por padrão; --aplicar; --firmware (BIOS/SSD, só na tomada)
  instalar-timer.sh              instala a autoanálise semanal (systemd de usuário)
systemd/                         unit + timer da autoanálise
docs/historico/                  registro de cada intervenção
```

## Uso com o Claude Code

```bash
cd governanca-debian
claude
> /analisar         # diagnóstico, não altera nada
> /atualizar        # fluxo completo, pede confirmação antes de aplicar
```

## Uso manual

```bash
scripts/analise.sh                         # relatório na tela
scripts/analise.sh -o relatorios/hoje.md   # relatório em arquivo
scripts/atualizar.sh                       # simulação
scripts/atualizar.sh --aplicar             # aplica (abre janela de senha via pkexec)
scripts/atualizar.sh --aplicar --firmware  # também grava firmware via fwupd
```

## Autoanálise automática

```bash
scripts/instalar-timer.sh            # toda segunda às 10h e 15 min após o boot
scripts/instalar-timer.sh --remover
```

Quando houver pendências, aparece uma notificação no desktop e o relatório fica em `relatorios/`.
Para a interpretação do Claude sem interação: `claude -p "/analisar"`.

## O que o `atualizar.sh --aplicar` faz

1. Adiciona `contrib non-free` aos repositórios do Debian (com backup do `sources.list`).
2. `apt-get update && apt-get full-upgrade`.
3. Se houver GPU NVIDIA: instala `nvidia-driver`, `nvidia-kernel-dkms`, headers e firmware.
4. Com Secure Boot ativo e a chave DKMS não registrada: importa a chave no MOK com uma senha aleatória
   e desliga o timeout do MokManager.
5. Atualiza os metadados do LVFS. Com `--firmware` e na tomada, grava o firmware.
6. Mostra se é preciso reiniciar e as instruções do MOK.

Log completo em `/var/log/governanca-debian/` (legível só pelo root).

## Secure Boot + NVIDIA: o passo manual

No reboot após o `--aplicar`, aparece a tela azul **Perform MOK management**:
**Enroll MOK → Continue → Yes → senha → Reboot**. Não escolha "Continue boot".

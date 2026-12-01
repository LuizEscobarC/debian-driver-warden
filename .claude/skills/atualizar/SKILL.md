---
name: atualizar
description: Atualização governada de pacotes, drivers (incluindo NVIDIA via DKMS com Secure Boot) e firmware deste Debian. Use quando o usuário pedir para atualizar drivers, sistema, placa de vídeo, BIOS ou firmware.
---

# /atualizar — atualização governada

Siga as etapas **em ordem**. Não pule a simulação.

1. **Antes:** rode `/analisar` (ou `scripts/analise.sh`) para registrar o estado inicial.
2. **Simulação:** rode `scripts/atualizar.sh` (sem flags). Mostre ao usuário, resumido, o que
   seria atualizado: pacotes, driver NVIDIA e firmware disponível.
3. **Confirmação:** pergunte se pode aplicar. Se houver firmware (BIOS/SSD) disponível,
   pergunte **separadamente** se deve gravá-lo e lembre que o notebook precisa estar na tomada.
4. **Aplicar:** rode `scripts/atualizar.sh --aplicar` (mais `--firmware` só se o usuário autorizou).
   Vai abrir uma janela gráfica de senha (pkexec): avise o usuário antes.
   Use timeout longo (600000 ms).
5. **Pós-aplicação:**
   - Se o script mostrar a caixa do MOK, repasse ao usuário a senha e as instruções
     **exatamente** (Enroll MOK → Continue → Yes → senha → Reboot; NÃO "Continue boot").
   - Se pedir reboot, peça ao usuário para reiniciar e avisar quando voltar.
6. **Verificação:** depois do reboot, rode `/analisar`. Só declare sucesso se o status for ✅.
   Se a chave MOK aparecer como não registrada, veja "Problemas conhecidos" no `CLAUDE.md`.
7. Registre o que foi feito em `docs/historico/AAAA-MM-DD-<assunto>.md`, sem números de série.

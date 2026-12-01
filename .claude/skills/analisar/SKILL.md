---
name: analisar
description: Autoanálise somente leitura de todos os dispositivos (PCI, USB, GPU Intel/NVIDIA, monitores/HDMI, áudio, Wi-Fi, Bluetooth, webcam, teclado/mouse sem fio, bateria, temperaturas, SSD), drivers, firmware, Secure Boot/MOK, DKMS e atualizações pendentes deste Debian. Use quando o usuário pedir para analisar, verificar, auditar ou checar o estado dos drivers/sistema, ou após um reboot depois de uma atualização.
---

# /analisar — autoanálise do sistema

1. Rode `scripts/analise.sh -o relatorios/analise-$(date +%Y%m%d-%H%M).md` e leia o relatório gerado.
2. Interprete o resultado para o usuário, em português:
   - Comece pelo **status** (✅ / ⚠️ / ❌) e pela tabela de resumo.
   - Para cada ⚠️ ou ❌, explique a causa provável e a ação recomendada. Consulte a seção
     "Problemas conhecidos" do `CLAUDE.md` antes de propor uma solução.
   - Itens ℹ️ são informativos: mencione-os só se tiverem relação com algo que o usuário relatou
     (ex.: GSP → engasgos; PreserveVideoMemoryAllocations → tela preta ao acordar; Dynamic Boost → jogos).
   - Para sintomas de GPU/HDMI/suspensão, consulte `docs/comunidade-rtx3050-debian13.md`.
   - Se tudo estiver ✅, diga isso em uma linha. Não repita o relatório inteiro.
3. Se houver ação a tomar, proponha `/atualizar`. **Não aplique nada nesta skill**: ela é só leitura.
4. Se descobrir um problema novo, ou um bug no próprio `analise.sh` (falso positivo/negativo),
   proponha corrigir o script e registrar a lição no `CLAUDE.md`.

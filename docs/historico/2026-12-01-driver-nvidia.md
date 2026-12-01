# 2026-12-01 — Driver NVIDIA proprietário + auditoria completa

## Estado inicial

| Componente | Estado |
|---|---|
| Debian 13.8, kernel 6.12.118 | em dia |
| BIOS Dell 1.37.0 (22/09/2026) | última versão no LVFS |
| Microcode 0x137 (`intel-microcode` 20260925) | em dia |
| Intel UHD (i915) + Mesa 25.0.7 | em dia |
| Wi-Fi, Ethernet, áudio, SSD NVMe | firmware em dia |
| **RTX 3050** | **nouveau**, sem CUDA |
| Repositórios | sem `contrib non-free` |

## Ações

1. Adicionados `contrib non-free` em `/etc/apt/sources.list`.
2. `apt update && apt full-upgrade`: nada pendente.
3. Instalados `linux-headers-amd64 nvidia-kernel-dkms nvidia-driver firmware-misc-nonfree`
   (98 pacotes, driver 550.163.01). O DKMS gerou a chave `/var/lib/dkms/mok.pub` e assinou os módulos.
4. `mokutil --import /var/lib/dkms/mok.pub` + reboot.

## Incidente

No primeiro reboot a chave **não** foi registrada: a tela do MokManager passou sem confirmação.
Sintoma: `nvidia-smi` falhava, a placa ficou sem driver (nouveau em blacklist) e o
`mokutil --test-key` respondeu "not enrolled".

Correção: importar a chave de novo + `mokutil --timeout -1`. No segundo reboot o usuário confirmou
o Enroll MOK.

## Estado final

`nvidia-smi`: RTX 3050 6GB, driver 550.163.01, CUDA 12.4, P8 7 W. Driver em uso: `nvidia`.

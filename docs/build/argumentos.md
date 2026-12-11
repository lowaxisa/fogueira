# Argumentos de build

O script é `build.ps1` na raiz do repositório e exige PowerShell 5.1+.

```powershell
./build.ps1 [-Target windows|linux|all] [-SkipIcon] [-Release] [-AllowDirty]
```

| Argumento | Valores | Padrão | Efeito |
|---|---|---|---|
| `-Target` | `windows`, `linux`, `all` | `all` | Alvo(s) x86_64 compilados. |
| `-SkipIcon` | switch | desligado | Não regenera `crates/gui/icon.ico`; usa o existente (que precisa existir). |
| `-Release` | switch | desligado | Força `all`, valida tag/árvore e monta o pacote `dist/release-v<versão>/`. |
| `-AllowDirty` | switch | desligado | Com `-Release`: permite árvore suja e tag fora do HEAD (teste do pacote). |

Exemplos:

```powershell
./build.ps1                 # Windows + Linux, ícone e licenças atualizados
./build.ps1 -Target linux   # só o binário Linux
./build.ps1 -SkipIcon       # reaproveita o icon.ico atual
./build.ps1 -Release       # pacote completo da versão do Cargo.toml
./build.ps1 -Release -AllowDirty  # empacota mesmo sem commit/tag final
```

O exit code é `1` se qualquer alvo pedido falhar; os alvos que deram certo
continuam no `dist/` e no resumo. Pipeline em [`pipeline.md`](pipeline.md),
saídas em [`saidas.md`](saidas.md) e processo de release em
[`release.md`](release.md).

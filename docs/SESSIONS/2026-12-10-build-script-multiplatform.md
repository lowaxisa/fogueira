# 2026-12-10 (4ª parte) — Sem migração, ícone no exe, build multiplataforma

## Objetivo

1. Remover o sistema de migração (projeto de um usuário só por ora).
2. Script de build `.ps1` que gera o ícone do executável (port do
   `fire_icon`) e prepara o launcher para multiplataforma: builds
   **Windows e Linux, só x86_64**.
3. Regenerar todas as licenças de terceiros.
4. Buildar tudo.

## O que foi feito

- **Migração removida**: `boot::migrate_legacy_user_dirs` (+ chamada e
  teste) e `normalize_active` no `AccountStore::load` (+ teste) apagados.
  Formato atual é o único suportado (`users/<username>/`, ativo por nome).
- **Ícone no exe**: port fiel de `fire_color`/`fire_icon` em PowerShell
  (`build.ps1`, PNG 256x256 via `System.Drawing`, container ICO) gerando
  `crates/gui/icon.ico` (gitignored). `crates/gui/build.rs` embute via
  `winresource` (build-dep nova) quando o alvo é Windows e o arquivo
  existe — sem ícone, o build segue só com aviso. Verificado: os bytes do
  PNG estão no PE do exe gerado.
- **`build.ps1`** (raiz): `-Target windows|linux|all` (default all),
  `-SkipIcon`. Gera o ícone, builda release x86_64 por alvo, copia para
  `dist/` (`fogueira-windows-x86_64.exe`, `fogueira-linux-x86_64`) e
  grava `dist/SHA256SUMS.txt`. Linux a partir do Windows via
  `cargo-zigbuild` + zig 0.14.0 (script baixa o zig oficial para
  `.tools/` e instala o cargo-zigbuild na primeira vez; requer rede).
  Falha de um alvo não derruba o outro; exit code reflete falhas.
- **LICENSES.md regenerado** do `cargo metadata` atual: 488 entradas
  (inclui `winresource`/`toml*` da nova build-dep e o `md-5` de volta),
  mesmo formato de antes.
- Launcher em teste rodando em paralelo durante a tarefa
  (`target/release/fogueira/fogueira.exe`, auto-instalado portátil).

## Verificação

- `cargo fmt/clippy --workspace --all-targets` limpos;
  `cargo test --workspace` 47 passed (2 live ignorados).
- `./build.ps1` (all): Windows 14,2 MB (ícone embutido conferido por
  assinatura do PNG no PE) e Linux 14,6 MB (magic ELF conferido),
  `SHA256SUMS.txt` com os dois hashes.

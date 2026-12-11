# 2026-12-11 — Build endurecido e documentação fatiada por tema

## Objetivo

Corrigir os achados confirmados da auditoria do `build.ps1` (P0+P1) e
reorganizar a documentação viva em um arquivo por tema, sem índices.

## Feito

- `build.ps1`: comandos nativos com stderr seguro no PowerShell 5.1;
  `--locked`; validação de tag/árvore limpa (`-AllowDirty` para teste);
  staging da release; `SHA256SUMS` em LF cobrindo todos os arquivos do
  pacote; licenças obrigatórias; regex da versão limitada à seção; ícone com
  arredondamento away-from-zero; versão do zig validada e zip conferido por
  SHA-256; `cargo-zigbuild` 0.24.1.
- Toolchain fixada em `rust-toolchain.toml` (1.100.0, alvos Windows/Linux) e
  `strip = "symbols"` no profile release.
- Binário Linux linkado para glibc 2.17.
- Docs fatiadas: `docs/arquitetura/`, `docs/status/`, `docs/FOGO/`
  (sintaxe, stdlib, contratos, drivers), `docs/linguagens/` e `docs/build/`.
  `ARCH.md` e `STATUS.md` deixaram de existir como godfiles.
- Links e mapa de donos atualizados em `AGENTS.md`, `RULES.md`, `README.md`,
  comentários de drivers `.f` e docs internas.

## Decisões

- `docs/SESSIONS/` continua histórico cronológico: um arquivo por sessão,
  não é fatiado por tema.
- Riscos residuais do build ficam em
  `docs/build/riscos-conhecidos.md`.

## Verificação

- Build Windows e Linux OK; Linux com glibc 2.17.
- `-Release -AllowDirty` testado; pacote gerado com hashes dos binários,
  licenças e notas.
- `SHA256SUMS` sem CR e hash dos dois binários conferido.
- Link check das docs vivas sem links quebrados.

## Próximos passos

- Revisão do usuário; sem commit, push ou move de tag nesta etapa.

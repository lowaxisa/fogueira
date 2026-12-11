# Pré-requisitos do build

Argumentos: [`argumentos.md`](argumentos.md). Pipeline: [`pipeline.md`](pipeline.md).

## Host e PowerShell

- Windows com PowerShell 5.1+.
- `.NET`/`System.Drawing` disponível (geração do `icon.ico`).

## Rust

- `rustup` instalado.
- Toolchain fixada em [`rust-toolchain.toml`](../../rust-toolchain.toml):
  canal `1.100.0`, componentes `rustfmt`/`clippy` e alvos
  `x86_64-pc-windows-msvc` e `x86_64-unknown-linux-gnu`.
- Em máquina nova o rustup baixa a toolchain e os componentes na primeira
  execução (requer rede).

## Build Linux a partir do Windows

- `zig` 0.14.0 no PATH ou baixado para `.tools/`.
- `cargo-zigbuild` 0.24.1 (instalado pelo script se faltar).
- Rede na primeira execução que instalar as ferramentas.
- O binário Linux é linkado contra a linha de base **glibc 2.17**.

O zip do zig é conferido por SHA-256 antes de ser extraído; a versão do zig
do PATH também é validada.

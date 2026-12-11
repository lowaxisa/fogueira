# Riscos conhecidos do build e da release

Estado e limitações gerais: [`docs/status/limitacoes.md`](../status/limitacoes.md).

- **Sem assinatura/proveniência:** exe sem Authenticode, tag sem PGP e sem
  attestation. O usuário não consegue atestar autor/origem pelo pacote.
- **`dist/` não é limpo:** artefatos antigos continuam lá e entram no
  `SHA256SUMS.txt` do `dist/` se presentes. `dist/fogueira/` pode misturar
  dados de execução e um exe antigo; nunca empacote essa pasta.
- **Ícone não bit-fiel e lento:** a geração em PowerShell aproxima o desenho
  Rust; `-SkipIcon` pode manter um ícone desatualizado.
- **Reprodutibilidade parcial:** sem `--remap-path-prefix`, caminhos da
  máquina podem entrar no binário. Toolchain pinada, mas `rust-version`
  (MSRV) não é declarado.
- **Feature `reqwest`:** o gate de licenças usa as features default do
  `cargo metadata`; ligar `reqwest` pode exigir licenças/OpenSSL extras e
  quebrar o cross-build Linux.
- **Runtime Linux não testado:** o build gera o ELF, mas dependências de
  execução da GUI (Vulkan/GL, X11/Wayland, xkbcommon) dependem do ambiente.
- **glibc 2.17:** o binário é linkado para essa linha de base, mas não foi
  executado numa distro real correspondente.
- **`-AllowDirty`:** permite pacote que não corresponde à tag; é só para
  teste.
- **Notas UTF-8:** o arquivo é UTF-8, mas a exibição no console pode variar.

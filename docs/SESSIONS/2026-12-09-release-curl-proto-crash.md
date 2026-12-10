# Correção pós-release: `--proto` do curl quebrava toda a rede + legado pré-1.13

## Objetivo

Diagnosticar o "erro crítico na release no driver `mojang.f`" relatado
após a 0.1.0: leitura do projeto inteiro com foco na cadeia
`mojang.f` → `http` (curl) → `game.rs`/`install.rs`/`launch.rs`,
reprodução em `--release` e correção.

## Causa-raiz (erro crítico da release)

- O endurecimento HTTP do FINAL STEP montou os flags do curl como
  `--proto "=http:https"` / `--proto-redir "=http:https"`
  (`crates/core/src/http/curl.rs`). A sintaxe do curl é **lista
  separada por vírgula** com `=` de restrição exata
  (`--proto "=http,https"`); com dois-pontos o curl recusava o
  argumento:
  `curl: unrecognized protocol 'http:https'` / `option --proto: is badly used here`
  (código de saída 2), em **toda** requisição — `request` e `download`
  compartilham o mesmo `run()`.
- O sintoma aparecia como erro do driver `mojang`
  (`Driver 'mojang' game_versions: ... curl falhou (código 2) ...`)
  porque `game_versions` é o primeiro tráfego de rede (lista de
  versões no boot); sem rede, nada mais funcionava (instalar, jogar,
  JVM, Explorar).
- Por que passou pelo FINAL STEP: o smoke portátil só conferiu a
  cópia/listagem da pasta `fogueira/`; os testes usam HTTP mockado
  (nunca chamam o `curl` real) e o teste live existente era só do
  Modrinth (ignorado). Nenhum caminho executava o binário da release
  contra a rede de verdade.

## Correção

- `http/curl.rs`: `=http:https` → `=http,https` nos dois flags,
  extraídos para `proto_flags()` (pura/testável) + teste unitário
  `proto_flags_usam_virgula`. Conferido na mão com o `curl.exe` do
  sistema (8.23.0 → HTTP 200 no manifesto).
- `games/mojang.f` (legado pré-1.13, achado na mesma investigação):
  versões sem `arguments` (≤1.12.2) geravam `game_args` vazio porque
  o driver ignorava `minecraftArguments`. Agora a string legada é
  dividida (tokens vazios pulados) em `game_args`; `jvm_args` segue
  vazio (o host adiciona `-cp`/flags).
- Testes: mockado `legado_usa_minecraft_arguments` e live ignorado
  `live_mojang_versions_e_plano` (padrão do `live_search_modrinth`),
  ambos em `crates/core/tests/minecraft_install.rs`.

## Decisões / verificações negativas

- **Natives nas versões atuais não são bug:** ao vivo (1.20.1, 26.4),
  a Mojang expressa natives como libraries separadas
  (`org.lwjgl:lwjgl-glfw:3.3.1:natives-windows` com `rules`). O
  driver as filtra por SO, os artifacts entram no classpath e o
  LWJGL extrai — `natives` vazio no plano está correto para o
  formato novo. Nada mudou aí.
- **SHA-1 do asset index** (a única linha que a release tocou no
  `mojang.f`): conferido ao vivo em 26.4/1.21.4/1.20.1/1.16.5/
  1.12.2/1.8.9 — bate em todas. Não era o problema.
- Raízes já semeadas mantêm `games/mojang.f` antigo (seed nunca
  sobrescreve): para pegar o fix legado nelas, apagar o arquivo
  semeado. A correção do curl vai no exe (sem dependência de seed).

## Verificação

- Reprodução antes do fix (`cargo test --release` com driver real):
  falha imediata em `game_versions` com o erro do curl acima.
- Depois do fix, ao vivo (`CurlClient` real, `--release`): 931
  versões; `game_plan` OK para 26.4, 26.4-rc-2, 1.21.4, 1.20.1,
  1.16.5, 1.12.2 (18 game args legados) e 1.8.9 (18).
- `cargo test --workspace` e `cargo test --release --workspace`
  verdes (incl. os 2 testes novos; live permanece ignorado na suíte
  e passa com `--ignored`); `clippy --workspace --all-targets`,
  `fmt --all --check`, `check -p fogueira-core --features reqwest`
  verdes.

## Próximos passos

- Smoke da release deve exercitar rede real (ao menos
  `game_versions`) antes de publicar — idealmente rodar o teste live
  com `--ignored` no passo de release.
- Tag `v0.1.0` deve sair desta correção (a anterior nunca funcionou
  online com o cliente curl padrão).

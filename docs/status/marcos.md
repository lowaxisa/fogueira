# Marcos de release

- **0.1.0 (2026-12-09):** auditoria completa (núcleo, GUI,
  segurança/HTTP endurecido, integridade por hash, portabilidade 100% na
  pasta `fogueira/`) + correção pós-release do `--proto` do curl
  (`=http,https`) e do legado pré-1.13 (`minecraftArguments`) no `mojang.f`.
  Validado ao vivo pelo usuário: mundo em instância vanilla offline e JVM
  gerenciada sem Java instalado.
  - Correção pós-release (já na 0.1.0): o `--proto` do curl estava
    `=http:https` (quebrava toda a rede; sintoma no driver `mojang`) →
    `=http,https` em `http/curl.rs` (`proto_flags()` + teste de
    regressão); o `mojang.f` passou a ler o legado
    `minecraftArguments` (pré-1.13). Detalhe nas sessões de 2026-12-09.
- **Tag `v1` retroativa:** sobre a release 0.1.0 (mantida também como
  `v0.1.0`). Versionamento em marco único (`v1`, `v2`, `v3`…) a partir da
  preparação da v2.
- **Preparação da v2 (2026-12-10, `2.0.0`) — concluída:** os 28 commits
  após a preparação da 0.1.1 (`963c7af`) foram colapsados em 8 commits
  temáticos por âncoras (i18n/rotinas/eras mojang → fontes v2 +
  `try/except` + auditoria → iced 0.14 + legado mojang → taxonomia
  find/load/root → splits de auditoria → runtime unificado → fix Fabric
  → instâncias por nome), preservando as árvores-âncora; o WIP de
  namespaces por presença (`register`/`network`, `misc/` + filtro
  `module`, hardening de `fs`, textos i18n de contrato) entrou fatiado
  em 6 commits. Entraram nesta preparação (parte **concluída** da
  2.0.0, não mais “em curso”): fontes Noto embutidas (subset OFL, ver
  `crates/gui/assets/fonts/OFL.txt`) — abrir o seletor de idioma
  paniquava a cache de glifos do cosmic-text no fallback de sistema
  p/ árabe/CJK; Fogo ganhou `try ... except ... end`; auditoria dos
  drivers shipped (3 subagentes) corrigiu `mojang`
  (`${user_properties}`), `temurin` (macOS `mac`+fallback x64), versões
  Fabric por jogo, `stable` do Quilt, URLs Maven vazias e
  `data`/tokens de processors no Forge/NeoForge e no `boot.f`
  (isolamento por arquivo, escrita atômica); **iced 0.14** (cosmic-text
  novo: a 0.13 paniquava com overflow da glyph cache na página
  Configurações em árabe) e **`RULES.md`** fixando a fronteira:
  Rust = UI + gerenciamento básico + linguagem Fogo; drivers `.f`
  sabem de linguagem/JVM/instalação (ex.: o `vanilla.f` legado declara
  o `-Djava.library.path` no plano; cache de plano invalidado por hash
  do fonte do driver). Registro entre módulos: os builtins diretos
  `function_call`/`function_export` são de todos, sem capacidade nem
  namespace (o antigo namespace `register`/`core` não existe mais);
  os namespaces restantes (`network`, `root`, `runtime`) são
  resolvidos do `meta()` por tabela única capacidade→namespace,
  compondo por união quando um `.f` declara várias (ver `RULES.md`).
  A capacidade `module` é só o marcador fora do domínio (`misc/`
  ganha automaticamente no loader; seleção filtra `c != "module"`).
  Fora do escopo: campo de versão no `meta()` de driver/idioma e shim
  de compatibilidade para `register.*`/`core.*` — a regra “sem versão
  na v1” de `FOGO/evolucao.md` segue valendo, e drivers antigos com
  `register.function_call`/`function_export` (ou sem `network`)
  quebram em runtime após o upgrade (o seed nunca sobrescreve:
  force a recriação em Configurações).
  - **Polimento pré-push (2026-12-10):** diagnósticos todos via `Text`
    (**417 chaves** em paridade, `err_default` do disco), `register`
    com gating estrito (sonda do `meta()` antes do topo), trio
    `-cp`/`${classpath}`/main declarado pelos drivers `load`,
    `java_major` no `generic_runner.f`, `content_paths` obrigatório e
    sem heurística `ERRO` no log — ver
    `docs/SESSIONS/2026-12-10-v2-polish-details.md`.
- **2.0.0 experimental (2026-12-11):** tag `v2.0.0` no polimento final
  (Explorar sob o mesmo overlay de mods não suportados do Conteúdo).
  Inclui a modularização por responsabilidade única (teto de 600
  linhas por arquivo de produção), o sistema de capacidades refeito
  (builtins diretos de registro + namespaces por união do `meta()`),
  os fixes de `FOGUEIRA_HOME`/`FOGUEIRA_NO_PORTABLE`/`meta.default` e
  o split da documentação em arquitetura/status. Release **experimental**:
  Forge/NeoForge ainda sem validação ao vivo (ver Limitações).
- **2.0.1 experimental HOTFIX (2026-12-11):** corrige a herança dos args do
  JSON de versão por loaders (Fabric/Quilt/Forge/NeoForge), a JVM resolvida
  antes do plano do loader, “Parar” durante a instalação, atualização de
  conteúdo que apagava o arquivo novo, lista de conteúdo obsoleta ao trocar/
  excluir instância, fechamento da janela com jogo órfão, `content_paths`
  sem validação de traversal, caminho de Java detectado sem confinamento,
  cache de versões acima do teto, `FOGUEIRA_HOME` relativa, `try` que
  reiniciava o orçamento de passos, log de sessão curto em 0 KB (flush no
  tick/saída) e a escolha do driver `runtime` genérico como provedor de
  download. Estrutura: o Fogo saiu do core para a crate `fogueira-fogo` e a
  fundação (paths/erros/i18n/HTTP/logging) para `fogueira-base`; o core
  reexporta as duas. Release notes em `dist/release-v2.0.1/`.

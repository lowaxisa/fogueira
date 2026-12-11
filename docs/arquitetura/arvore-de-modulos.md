# Árvore de módulos

Quatro crates: `base` (fundação compartilhada), `fogo` (linguagem), `core`
(domínio, reexporta `base` e `fogo`) e `gui` (casca iced).

`crates/base/src` (pacote `fogueira-base`):

```
lib.rs
error.rs                 # FogueiraError + Result
paths.rs                 # layout de diretórios (raiz portátil/ProjectDirs/FOGUEIRA_HOME)
logging.rs               # logs/fogueira-<sessão>.log + espelho fogueira.log (32 arqs/10 MB; LineWriter: cada linha vai ao disco)
util.rs                  # utilitários pequenos
languages.rs             # Language (meta dos JSONs em disco, sem idioma conhecido)/Text -> mapa
  seed.rs                # tabela de seed dos JSONs default
  tests.rs               # descoberta/paridade
  text.rs                # enum Text (variantes por local de uso)
  text_key.rs            # key(): chave do JSON de cada variante Text
  text_from.rs           # from_key(): chave do JSON -> variante
http/
  mod.rs                 # trait HttpClient + helpers (get_text, sha1/sha256, download_file)
  curl.rs                # CurlClient (padrão; curl do sistema via arquivos temp)
  reqwest.rs             # ReqwestClient (feature `reqwest`)
../assets/languages/     # 9 JSONs shipped (english é o meta.default)
```

`crates/fogo/src` (pacote `fogueira-fogo`, ver `docs/FOGO/visao-geral.md`):

```
lib.rs                   # FogoModule: carregar .f e chamar funções do contrato
lexer.rs                 # tokens + linha/coluna (tolera BOM)
ast.rs                   # nós de expressão/statement
parser/                  # recursive descent por precedência (mod: cursor/parse; guards: tetos anti-aninhamento; stmt; expr)
value.rs                 # Value, truthiness, igualdade, conversões
interp/                  # avaliador tree-walking + escopos + limites (mod: exec/eval; call; index)
stdlib/                  # builtins puros + registro (builtins diretos) + namespaces por capacidade (mod: helpers/path; pure; register; network; json)
fs_api.rs                # namespace fs escopado (root gravável / runtime read-only)
super_api.rs             # process.spawn/kill/wait + http.download (só root aceito)
error.rs                 # FogoError com posição
```

`crates/core/src` (pacote `fogueira-core`):

```
lib.rs                   # reexporta fogueira_base::{error,http,logging,paths,util} e fogueira_fogo como fogo
boot.rs                  # ensure_defaults: semeia drivers+idiomas (só onde faltam) e roda as rotinas de boot
settings.rs              # preferências por usuário (users/<username>/settings.json)
accounts.rs              # contas offline; pasta pelo nome literal, player_uuid v4 padrão (v3/v4/custom na edição)
instance.rs              # Instance (folder é a identidade; sem id/UUID) + LoaderRef opaca (kind:version)
languages.rs             # extensão de domínio: current_language/err (conta ativa + settings)
drivers.rs               # DriverRegistry genérico (só lê do disco)
  seed.rs                  # tabela de seed/recriação do boot
  routines.rs              # rotinas root de boot/periódicas
  tests.rs                 # testes de gating de capacidades e registro
sources/
  mod.rs                 # tipos normalizados + trait ModSource + ContentKind
  runtime.rs             # FogoSource: adapta driver `source` ao trait
minecraft/
  mod.rs                 # declarações do módulo minecraft
  game.rs                # FogoGame (capacidade `game`) -> GamePlan
  version_args.rs        # merge dos args do JSON de versão herdado por loader
  install.rs             # executa plano: client/libraries/assets/natives (SHA-1, paralelo)
  launch.rs              # classpath/args/spawn com streaming
java/
  mod.rs                 # declarações do módulo java
  runtime.rs             # FogoRuntime (capacidade `runtime`) -> candidatos + flags
  manager.rs             # selecionar/baixar/extrair/validar JVM (SHA-256); flags vêm do driver
loaders/
  mod.rs                 # FogoLoader (capacidade `loader`) -> LoaderPlan, ContentPaths
  plan.rs                # executor: libraries/files/processors (client), merge no launch
content/
  mod.rs                 # install_content_file + install_modpack (.mrpack)
  metadata.rs            # metadados de formatos públicos (fabric/quilt/mods.toml/pack.mcmeta)
  scan.rs                # varrer diretórios da instância
  index.rs               # .fogueira-content.json (proveniência)
  manage.rs              # toggle (.disabled) / excluir
  version_range.rs       # faixas estilo Maven
../assets/drivers/       # defaults SOMENTE p/ o boot semear em disco
  find/                  # mojang.f, temurin.f, modrinth.f
  load/                  # vanilla.f, fabric.f, quilt.f, forge.f, neoforge.f, generic_runner.f
  root/                  # boot.f, routine.f, utils.f
# <raiz>/drivers/misc/: criada vazia no boot — libs do usuário, ganham `module` no loader
```

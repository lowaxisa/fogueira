# 6. Contratos de API dos drivers (por capacidade)

`meta()` é obrigatória. Ela declara **quais capacidades** o driver implementa; o
host instala um adaptador Rust para cada uma e valida os retornos.

**Regra de ouro:** o driver **descreve**, o Rust **executa**. O `.f` só faz
HTTP/JSON e devolve dados ou um **plano**; nunca escreve em disco, extrai arquivos
nem roda processos. **Exceção:** a categoria `root` (§6.6) recebe o
`fs` escopado à raiz de dados para manutenção (migrações etc.).

| Capacidade | Funções |
|------------|---------|
| `source`   | `search`, `project`, `versions` (obrig.); `hash_lookup` (opc.) |
| `loader`   | `loader_versions`, `loader_plan`; `content_paths` (obrig. no driver dono da instância) |
| `runtime`  | `runtime_versions`; `runtime_flags`, `java_exe`, `java_major` (opc.) |
| `game`     | `game_versions`, `game_plan` |
| `root`     | `start_on_boot(ctx)` (todo boot); `routine(ctx)` (periódico, `routine_sleep_time` do meta) |
| `network`  | (stdlib) namespaces `http`/`archive` — sem ela, rede nem é instalada |
| — (builtins) | registro entre módulos: `function_export`/`function_call` diretos, de todos e sem capacidade (`utils.f`, `routine.f`, `boot.f`) |
| `module`   | (marcador) nenhum namespace/função: lib fora do domínio — a seleção filtra `c != "module"`; `misc/` ganha no loader |

### 6.1 `meta()` (obrigatória)

```lua
return {
  id = "modrinth",                -- único, minúsculo
  name = "Modrinth",              -- exibição
  capabilities = ["source"],      -- domínio: source|loader|runtime|game|root; stdlib: network; marcador: module
  kinds = ["mod", "resourcepack", "shader", "modpack", "datapack"], -- só source
  mods = true,                     -- só loader/game: suporta mods (vanilla: false)
  default = true,                  -- loader/runtime-load padrão quando o host não escolhe
  routine_sleep_time = 30000,      -- só root: período de routine(ctx)
}
```

- `capabilities`: categorias implementadas. Por compatibilidade, os nomes
  granulares de source (`search`, `project`, `versions`, `hash_lookup`)
  também são aceitos e **implicam** `source`.
- `kinds`: só para `source`; subconjunto de `mod`, `resourcepack`, `shader`,
  `modpack`, `datapack`.
- Um driver pode ter mais de uma capacidade (ex.: uma fonte que também instala
  um loader).
- Capacidades de stdlib são ortogonais às de domínio e compõem por
  união (resolvidas do `meta()` sondado): `network` libera os
  namespaces `http`/`archive`, `root` (só em `root/`) libera
  `fs`/`process`/`http.download`/`path`, `runtime` libera a visão
  read-only de `java/` + `path` — no combo `root`+`runtime` vale
  o `fs` gravável da raiz de dados. Sem a capacidade, o namespace
  nem é instalado (builtins puros são de todos). O registro entre
  módulos não é capacidade: `function_export`/`function_call`
  são builtins diretos (§6.7). Ver `stdlib.md`.
- Pastas são organização: `find/` (baixa), `load/` (planeja),
  `root/` (serviços), `misc/` (código qualquer/lib). A seleção de
  domínio não olha a pasta: filtra pela capacidade **`module`**
  (`c != "module"`) — tudo em `misc/` ganha `module`
  automaticamente no loader (única exceção por pasta), e
  declará-la em qualquer pasta tira o driver do domínio (um
  loader com `module` não aparece como loader).

### 6.2 Capacidade `source` (conteúdo)

Funções que recebem `ctx` (mapa) e devolvem formatos normalizados.

#### 6.2.1 `search(ctx)`

`ctx`:
- `query: string`
- `kind?: string` (um dos `kinds`)
- `game_version?: string` (ex.: `"1.20.1"`)
- `loader?: string` (`"fabric"`, `"forge"`, `"quilt"`, `"neoforge"`, ...)
- `sort?: string` (`"relevance"`, `"downloads"`, `"newest"`, ...)
- `limit: number`, `offset: number`

Retorno:
```lua
{
  total = 123,
  items = [
    { id = "...", slug = "?", name = "...", description = "?",
      icon = "?", downloads = 0, author = "?", kind = "mod" },
  ],
}
```
Campos com `?` são opcionais.

#### 6.2.2 `project(ctx)`

`ctx`: `project_id: string`.
Retorno: `{ id, slug?, name, description?, icon?, downloads? }`.

#### 6.2.3 `versions(ctx)`

`ctx`: `project_id: string`, `game_version?: string`, `loader?: string`.
Retorno: lista de **version**:
```lua
{
  version_id = "...",
  name = "?",
  game_versions = ["1.20.1"],
  loaders = ["fabric"],
  release_type = "release",         -- "release" | "beta" | "alpha"
  version_number = "?",             -- número de versão declarado pela fonte
  date_published = "?",             -- ISO 8601, quando a fonte declara
  dependencies = [ { project_id = "?", version_id = "?", kind = "required" } ],
  files = [
    { url = "https://...", filename = "mod.jar",
      sha1 = "?", sha512 = "?", size = 123, primary = true },
  ],
}
```

#### 6.2.4 `hash_lookup(ctx)` (opcional)

`ctx`: `sha1: string`.
Retorno: um **version** (como acima) ou `nil` se não encontrado. Usado para
identificar mods adicionados manualmente.

#### 6.2.5 `download(ctx)` (reservado — não chamado pelo host)

O host instala direto a partir de `files[].url` das versões retornadas por
`versions(ctx)`/`hash_lookup(ctx)`. Uma função `download(ctx)` declarada pelo
driver é **ignorada**; resolução de URL/CDN via driver não é suportada.

- **Shipped:** `modrinth.f` (`find/`) — implementa
  `search`/`project`/`versions`/`hash_lookup` (capacidade `source` via nomes
  granulares) + `network`, via API do Modrinth.

### 6.3 Capacidade `loader` (instaladores)

Descreve como obter versões do loader e como montar a instalação, **sem executar
nada**.

```lua
function loader_versions(ctx) -> [version] end   -- obrigatória
function loader_plan(ctx) -> plan end             -- obrigatória
```

`loader_versions(ctx)`:
- `ctx`: `game_version: string`.
- Retorno: `[ { version_id = "...", stable = true } ]` (ordem do driver; o host
  pode ordenar/filtrar).

`loader_plan(ctx)`:
- `ctx`: `game_version: string`, `loader_version: string`, mais
  `os`/`arch`/`features` do host (para o driver filtrar `rules`).
- Retorno (plano declarativo consumido pelo núcleo estável):

```lua
{
  inherits_from = "1.20.1",        -- versão base cujo JSON será mesclado
  main_class = "?",                -- opcional: substitui Main-Class
  version_json = "?",              -- opcional: JSON de versão pronto (mapa)
  libraries = [                    -- entram no classpath
    { name = "grupo:arte:versao", url = "https://...", sha1 = "?", path = "?" },
  ],
  files = [                        -- arquivos brutos que o host baixa
    { url = "https://...", path = "libraries/...", sha1 = "?", size = 0 },
  ],
  processors = [                   -- opcional: o host executa na JVM gerenciada
    { main = "caminho/do.jar", classpath = ["..."], args = ["..."],
      sides = ["client"], outputs = ["..."] },
  ],
  args = { jvm = [], game = [] },  -- argumentos extras
  data = {},                       -- mapa opcional de dados do plano (ex.: entradas nomeadas)
}
```

- **`args.jvm` fecha com o trio do lançamento:** os últimos três tokens
  são `-cp`, `${classpath}` e a main class, declarados **pelo driver do
  loader** (o host só substitui `${classpath}`/`${natives_directory}`/
  `${launcher_name}`/`${launcher_version}` e anexa os `game` args depois;
  o campo `main_class` do plano é só informativo). As flags do driver de
  runtime e os `java_args` da instância vêm **antes** desse trio.

Execução no núcleo (mecânica estável): baixar `files`/`libraries` (verificando
hashes) → mesclar `version_json`/`inherits_from` sobre o JSON base → substituir
os placeholders dos `args` → rodar `processors` com a JVM gerenciada → lançar.

Como montar o plano (quais endpoints consultar, quais campos extrair) é
decisão de cada driver: o host consome **sempre o mesmo formato** acima —
`libraries`, `files`, `processors`, `args` e `data` — qualquer que seja a
origem dos dados no `.f`.

- **Conteúdo:** `content_paths(ctx)` (obrigatória no driver dono da
  instância) devolve
  `{ mod = "mods", resourcepack = "resourcepacks", shader = "shaderpacks", datapack = "datapacks" }`
  — os subdiretórios do game dir onde cada tipo deve ser instalado **nesta**
  instalação. Quem sabe onde colocar cada coisa é o driver do loader da
  instância; a fonte só sabe buscar/baixar. Sem a função ou sem um dos quatro
  campos, instalar/listar conteúdo dessa instância é erro — não há padrão no
  núcleo.

- **Shipped:** `vanilla.f` (`load/`, init vanilla — `default = true`,
  `mods = false`), `fabric.f`, `quilt.f`, `forge.f`, `neoforge.f` (`load/`,
  loaders de mods).

### 6.4 Capacidade `runtime` (JVM)

```lua
function runtime_versions(ctx) -> [runtime] end  -- obrigatória
function runtime_flags(ctx) -> [string] end      -- opcional
```

- `ctx`: `os: string` (`windows`/`linux`/`macos`), `arch: string`,
  `major: number`.
- Retorno:
  `[ { id, version, os, arch, url, sha256?, size?, archive = "zip"|"tar.gz" } ]`.
- O host baixa, verifica, extrai e escolhe o `java` resultante. O driver não
  executa nada.
- `runtime_flags(ctx)` (opcional): `ctx` = `{ major }`; devolve a
  **política de flags literal** da JVM daquele provedor (heap/GC inclusos),
  ex.: `["-Xms2G", "-Xmx2G", "-XX:+UseG1GC", ...]`. Nenhum argumento Java —
  nem os de memória — mora no núcleo: sem a função, nenhuma flag extra é
  adicionada. Os argumentos editados por instância vêm depois dessas flags.
- `java_exe(ctx)` (lado *load* do detector): `ctx` = `{ major, os, arch,
  java_dir, candidates }`; devolve o **caminho** do executável ou `nil`.
  O driver `runtime` enxerga `java/` read-only (`fs`) e sonda
  `path.exists` nos candidatos — olha e devolve caminho, não executa nada.
- `java_major(ctx)`: `ctx` = `{ output }` (saída completa de
  `java -version`); devolve o **major** numérico ou `nil` (ex.: `"1.8.0_392"`
  → 8 no esquema legado, `"17.0.9"` → 17). Sem a função, nenhum candidato
  de sistema é aceito (a detecção é só um atalho antes do download).
- **Shipped:** `temurin.f` (`find/`, download — candidatos via Adoptium)
  e `generic_runner.f` (`load/`, par de qualquer runtime pelo `id` ou
  `default = true`: `runtime_flags` + `java_exe` + `java_major`).

### 6.5 Capacidade `game` (manifesto e plano de instalação)

O driver sabe **como instalar** a versão: onde fica o manifesto, como achar a
versão e como montar o plano normalizado. O núcleo só executa a mecânica
estável (download, hash, extração, classpath, launch).

```lua
function game_versions(ctx) -> [ { id, type, url, sha1? } ] end  -- obrigatória
function game_plan(ctx) -> plan end                              -- obrigatória
```

- `ctx` de `game_plan`: `{ version_id, os, arch, features }` (`os` nos nomes
  da origem, ex.: `windows`/`osx`/`linux`).
- `plan` retornado:

```json
{
  "version_id": "26.4",
  "main_class": "net.minecraft.client.main.Main",
  "java_major": 21,
  "jvm_args": ["..."],
  "game_args": ["..."],
  "client": {"url": "...", "sha1": "...", "size": 123},
  "libraries": [
    {"name": "g:a:1", "artifact": {"path": "...", "url": "...", "sha1": "..."},
     "classifiers": {"natives-windows": {"path": "...", "url": "..."}},
     "natives": {"windows": "natives-windows"}}
  ],
  "asset_index": {"id": "26.4", "url": "...",
                  "objects_url": "https://.../{prefix}/{hash}"}
}
```

- O driver já filtra `rules` (libraries/args inaplicáveis não entram no plano)
  e achata args (strings e `{rules, value}`). O host substitui os
  placeholders `${auth_player_name}`, `${version_name}`, `${game_directory}`,
  `${assets_root}`, `${assets_index_name}`, `${auth_uuid}`,
  `${auth_access_token}`, `${user_type}`, `${version_type}`, `${clientid}`,
  `${auth_xuid}`, `${classpath}`, `${natives_directory}`, `${launcher_name}` e
  `${launcher_version}`; depois baixa/verifica tudo, extrai natives do
  classifier do SO e lança. A URL de cada objeto de asset é montada do modelo
  `objects_url` do plano (`{prefix}`/`{hash}`).
- Versões legadas (pré-1.13) não têm `arguments`: nelas o driver do jogo
  divide a string `minecraftArguments` em `game_args` (`jvm_args` fica
  vazio; o trio `-cp`/`${classpath}`/main class é declarado pelo loader
  de init — ver §6.3 — e o host só substitui placeholders, anexando as
  flags de runtime/instância antes dele).
- Natives nas versões atuais vêm como libraries separadas
  (`<coord>:natives-<os>` com `rules`): entram como artifacts comuns no
  classpath e o LWJGL extrai; o campo `natives` legado (mapa OS→classifier)
  segue suportado pelo host quando presente.
- Eras de argumentos (testado ao vivo, rd → 26.x): `arguments {jvm, game}`
  de 1.13 em diante; antes, `minecraftArguments` (string única) vira
  `game_args` com placeholders legados normalizados pelo driver
  (`${auth_session}` → `${auth_access_token}`, `${game_assets}` →
  `${assets_root}`) e `java_major = 8` quando a versão não declara
  `javaVersion` (era 1.6.x). `os.version` de `rules` não é avaliado pelo
  driver (sem efeito prático nos dados atuais).

- **Shipped:** `mojang.f` (`find/`, capacidade `game`): versões via
  `version_manifest_v2`, plano só de download (client/libraries/assets);
  args de lançamento são do loader de init (`load/vanilla.f` ou loader de
  mods).

### 6.6 Capacidade `root` (serviços de background, super API)

Drivers em `drivers/root/*.f` são **roots**: serviços com a super API
(`fs` na raiz de dados inteira, `process.spawn/kill/wait`,
`http.download`). **Aceite como root** só quem está na pasta `root/`
**e** declara `root` em `capabilities` no `meta` — só ele recebe a
super API e roda `start_on_boot`/`routine` (se declarar no meta).
Arquivos shipped:

- **`boot.f`** — meta `start_on_boot = true`; `start_on_boot(ctx)` roda **em todo boot**, depois da semeadura
  de defaults e antes de a GUI carregar idiomas/configurações.
- **`routine.f`** — meta `is_routine = true` + `routine_sleep_time`;
  `routine(ctx)` roda **a cada `routine_sleep_time`** (do
  `meta()` do arquivo; padrão 5000ms sem declaração) no tick da GUI.
- **`utils.f`** — libzinha de helpers exportados (sem capacidade
  nenhuma; não é serviço `root`: sem super API/`start_on_boot`/
  `routine` — mora em `root/` mas só exporta helpers via builtin
  `function_call`), pra não repetir código.

Qualquer outro `.f` em `root/` também pode declarar
`start_on_boot`/`is_routine` no meta e é chamado do mesmo jeito.
`ctx = { root = "<raiz de dados>" }`. Erro num serviço é logado e não
derruba o boot nem os outros. É aqui que mora **toda migração de
formato** (o núcleo não embute nenhuma): a shipped `boot.f` injeta o
bloco `meta` em JSONs de idioma antigos, preservando os textos, e
migra o layout de instâncias e o `settings.json` legado da raiz.
Roots são o caminho para o usuário adaptar em `.f` o que o launcher
não suporta nativamente, sem recompilar — a válvula de escape se a
API genérica do Rust ficar velha demais.

**Super API:** só esta categoria recebe `fs`, `process`,
`http.download` e `path.exists` da stdlib. Escopos e operações são os de
[`stdlib.md`](stdlib.md) (dono do namespace). `http.download` é da
capacidade `root` (escreve arquivo) e independe de `network`;
`http.request`/`get` e `archive.json_at` são da capacidade `network`,
declarada à parte.

### 6.7 Registro entre módulos (builtins diretos)

Usar o registro não é poder de `root` nem capacidade nenhuma:
`function_export` e `function_call` são **builtins diretos**,
de todos (como `len`/`push`), em qualquer pasta (`find/`,
`load/`, `root/` e `misc/` inclusa) — nenhuma sondagem de
`meta()` liga/desliga o registro, e chamar no topo nunca derruba
o load por causa disso:

```lua
-- no topo do .f: exporta só estas (chamáveis pelo meta.id deste arquivo)
function_export(["ping"])

function ping(call_filepath, call_fileregister)
  return "pong"
end
```

```lua
-- em qualquer módulo:
r = function_call("example-routine", "ping", [])
```

- `function_export(["nome", ...])`: declara quais funções **deste**
  arquivo vão ao registro. A publicação acontece no load, com as
  funções confirmadas no módulo.
- `function_call(registro, função, args)`: `registro` é o
  `meta.id` do alvo; `args` é um array (ou `nil`); **devolve** o
  retorno da função. Função não exportada (fora da lista ou alvo
  inexistente) é erro.
- A função exportada recebe **sempre** `call_filepath` e
  `call_fileregister` (caminho do `.f` e `meta.id` de **quem chamou**)
  antes dos seus argumentos declarados.
- Um módulo pode chamar outro, a si mesmo e rotinas (recursão
  limitada por `max_depth` do interpretador).
- Não existem namespaces `register` nem `core`.

### 6.8 Capacidade `module` (lib fora do domínio)

`module` **não libera namespace nenhum** — é um marcador:
quem tem `module` é lib/módulo avulso, fora da seleção de
domínio do Rust (fontes, loaders, runtimes, infos da UI),
embora siga acessível pelo registro via builtin `function_call`.
Tudo que mora em `misc/` ganha `module` **automaticamente no
loader** (sem declarar, sem duplicar se já declarado) — é a
única exceção por pasta do carregamento, feita pra o resto do
código filtrar só por capacidade (`iter_where(|d|
!d.has_capability("module"))`, espelhado em
`Driver::is_domain_driver()`), nunca pela pasta. Declarar
`module` num driver de `find/`/`load/` tem o mesmo efeito.


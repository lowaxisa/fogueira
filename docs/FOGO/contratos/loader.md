# Capacidade `loader` (instaladores)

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
  o `main_class` também decide a herança dos args da versão base). As flags do driver de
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

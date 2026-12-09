# Fogo — sub-linguagem de drivers

**Fogo** é uma pequena linguagem interpretada, embutida no Fogueira, usada para
escrever **drivers de tudo que varia** no ecossistema Minecraft. O núcleo em Rust
gerencia o que **não muda** (estado da instância, layout de arquivos, downloads e
hashes, montagem de classpath, launch da JVM, UI); o driver `.f` descreve apenas o
que é **externo e mutável** e devolve **dados/planos declarativos** que o Rust
executa.

Drivers são agrupados por **capacidade** (ver seção 6):

| Capacidade | Exemplos | Estado |
|------------|----------|--------|
| `source`   | Modrinth, CurseForge | **implementado** |
| `loader`   | Fabric, Quilt, Forge, NeoForge | contrato definido |
| `runtime`  | Temurin, GraalVM, OpenJ9 | contrato definido |
| `game`     | manifesto de versões da Mojang | reservado |

Assim, mesmo um launcher antigo continua suportando fontes e instaladores novos
trocando o `.f`, sem recompilar.

- Inspirada em **Lua** (blocos com `end`, `..`, `nil`) e **Python**
  (indentação visual, `and/or/not`, listas/mapas, índices base 0).
- **Desempenho não importa.** Implementação escolhida: **interpretador por
  árvore (tree-walking)** sobre o texto, sem bytecode (pode evoluir depois).
- O que importa é **seguir o contrato de capacidade** (seção 6).

Status: interpretador tree-walking **implementado** em `crates/core/src/fogo`;
capacidade `source` funcional (drivers `modrinth.f`/`curseforge.f`). Os contratos
`loader`/`runtime` estão especificados aqui; os adaptadores Rust entram nas fases
2/3 (ver `docs/PLAN.md`).

---

## 1. Valores

| Tipo       | Exemplos |
|------------|----------|
| `nil`      | `nil` |
| `boolean`  | `true`, `false` |
| `number`   | `42`, `3.14` (tudo `f64`) |
| `string`   | `"olá"`, `'ok'` |
| `list`     | `[1, 2, 3]` |
| `map`      | `{ id = "x", "User-Agent" = "..." }` |
| `function` | `function(a) return a end` (closures) |

**Listas e mapas são tipos distintos** (diferente de Lua). `[]` = lista vazia;
`{}` = mapa vazio. **Índices base 0.**

## 2. Léxico

- Comentários de linha: `//` até o fim da linha (somente `//`).
- Strings: `"..."` ou `'...'`, escapes `\n \t \r \" \' \\`.
- Números: `123`, `3.14` (sem hex).
- Palavras-chave: `local function if then elseif else end while do for in
  return break and or not nil true false`.
- Identificadores: `[A-Za-z_][A-Za-z0-9_]*`.

## 3. Gramática (EBNF simplificada)

```ebnf
program        := statement*

statement      := localFunc | funcDecl | localDecl | ifStmt | whileStmt
                | forStmt | returnStmt | breakStmt | assignOrExpr

localFunc      := "local" "function" NAME "(" params ")" block "end"
funcDecl       := "function" NAME "(" params ")" block "end"
localDecl      := "local" NAME "=" expr
ifStmt         := "if" expr "then" block
                  ( "elseif" expr "then" block )*
                  ( "else" block )? "end"
whileStmt      := "while" expr "do" block "end"
forStmt        := "for" NAME ("," NAME)? "in" expr "do" block "end"
returnStmt     := "return" expr?
breakStmt      := "break"
assignOrExpr   := expr ( "=" expr )?          -- "=" só se expr for lvalue

block          := statement*

expr           := or
or             := and ( "or" and )*
and            := equality ( "and" equality )*
equality       := comparison ( ("==" | "!=") comparison )*
comparison     := concat ( ("<" | "<=" | ">" | ">=") concat )*
concat         := additive ( ".." additive )*
additive       := mul ( ("+" | "-") mul )*
mul            := unary ( ("*" | "/" | "%") unary )*
unary          := ("not" | "-") unary | postfix
postfix        := primary ( "." NAME | "[" expr "]" | "(" args ")" )*
primary        := NUMBER | STRING | "nil" | "true" | "false"
                | NAME | "(" expr ")" | list | map | funcLit
list           := "[" ( expr ("," expr)* )? "]"
map            := "{" ( entry ("," entry)* )? "}"
entry          := ( NAME | STRING ) "=" expr
funcLit        := "function" "(" params ")" block "end"

params         := ( NAME ("," NAME)* )?
args           := ( expr ("," expr)* )?
```

Precedência (baixa → alta): `or`, `and`, `== !=`, `< <= > >=`, `..`,
`+ -`, `* / %`, unário `not -`, pós-fixos (`.`, `[]`, chamada).

Semicolons são opcionais; quebras de linha não são significativas.

## 4. Semântica

- **Escopo:** `local` cria em escopo de bloco. `x = expr` sem `local` atualiza
  variável existente ou cria global do módulo.
- **Atribuição:** `nome = v`, `obj.campo = v`, `lista[i] = v`.
- **Truthiness:** apenas `nil` e `false` são falsos; todo o resto é verdadeiro.
- **`and` / `or`:** curtos-circuitos estilo Lua, **retornam operandos**
  (`a or b` = `a` se truthy, senão `b`).
- **`..`:** concatenação; coage `number`/`bool`/`nil` para string. Lista/mapa
  em `..` gera erro.
- **`==` / `!=`:** por valor para nil/bool/number/string; listas e mapas
  comparam por **referência**.
- **Comparações** de tipos incompatíveis: `<` etc. geram erro; `==` = `false`.
- **`for a, b in x`:**
  - `x` lista → `a` = índice, `b` = valor.
  - `x` mapa → `a` = chave, `b` = valor.
  - `for v in lista do` → `v` = valor (com um só nome).
- **`break` / `return`** propagam até o bloco de função/loop.
- **Funções** são valores de primeira classe e closures.

## 5. Biblioteca padrão (fornecida pelo host)

Funções globais disponíveis aos drivers:

### Rede
- `http.request(req) -> { status, headers, body }`
  - `req.method` (padrão `"GET"`), `req.url` (**obrigatório**),
    `req.headers` (mapa), `req.query` (mapa → URL-encoded),
    `req.body` (string).
  - Só `http`/`https`. Resposta com `body` em string.
- `http.get(url, headers?)` — atalho para `GET`.

### JSON / ambiente / URL
- `json.parse(s) -> value` (erro se inválido)
- `json.encode(v) -> string`
- `env.get(name) -> string|nil` (só variáveis com prefixo `FOGUEIRA_`)
- `url.encode(s) -> string` (percent-encoding)

### Strings / utilidades
- `len(x)` — tamanho de string/lista ou nº de chaves do mapa.
- `type(x)` — `"nil" | "boolean" | "number" | "string" | "list" | "map" | "function"`.
- `tostring(x)`, `tonumber(x)`
- `str.split(s, sep) -> list`, `str.join(list, sep) -> string`
- `str.lower(s)`, `str.upper(s)`, `str.trim(s)`, `str.replace(s, from, to)`
- `str.contains(s, sub)`, `str.starts_with(s, prefix)`
- `push(list, value)` — adiciona ao fim (muta a lista).
- `keys(map) -> list`
- `range(n) -> list` — `[0, 1, ..., n-1]`

### Diagnóstico
- `log.info(msg)`, `log.warn(msg)`, `log.error(msg)`
- `assert(cond, msg?)`
- `error(msg)` — aborta o driver com erro.

> **Sandbox:** sem acesso a arquivos/processos; `env.get` restrito a
> `FOGUEIRA_*`; limites de passos, profundidade de chamada e tamanho de
> resposta para evitar loops/abuso.

## 6. Contratos de API dos drivers (por capacidade)

`meta()` é obrigatória. Ela declara **quais capacidades** o driver implementa; o
host instala um adaptador Rust para cada uma e valida os retornos.

**Regra de ouro:** o driver **descreve**, o Rust **executa**. O `.f` só faz
HTTP/JSON e devolve dados ou um **plano**; nunca escreve em disco, extrai arquivos
nem roda processos.

| Capacidade | Funções |
|------------|---------|
| `source`   | `search`, `project`, `versions` (obrig.); `hash_lookup`, `download` (opc.) |
| `loader`   | `loader_versions`, `loader_plan` |
| `runtime`  | `runtime_versions` |
| `game`     | `game_versions`, `game_version` (reservado) |

### 6.1 `meta()` (obrigatória)

```lua
return {
  api = 1,                        -- versão do contrato
  id = "modrinth",                -- único, minúsculo
  name = "Modrinth",              -- exibição
  capabilities = ["source"],      -- source | loader | runtime | game
  kinds = ["mod", "resourcepack", "shader", "modpack", "datapack"], -- só source
}
```

- `capabilities`: categorias implementadas. Por compatibilidade, os nomes
  granulares de source (`search`, `project`, `versions`, `hash_lookup`,
  `download`) também são aceitos e **implicam** `source`.
- `kinds`: só para `source`; subconjunto de `mod`, `resourcepack`, `shader`,
  `modpack`, `datapack`, `world`.
- Um driver pode ter mais de uma capacidade (ex.: uma fonte que também instala
  um loader).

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

#### 6.2.5 `download(ctx)` (opcional)

`ctx`: `file: file`, `project_id?: string`.
Retorno: `{ url = "https://...", headers? = { ... } }`. Usado quando a URL final
não vem pronta em `files` (ex.: CDN que exige resolução).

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
- `ctx`: `game_version: string`, `loader_version: string`.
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
  processors = [                   -- opcional (Forge/NeoForge): o host executa
    { classpath = ["..."], args = ["..."], inputs = {}, outputs = {} },
  ],
  args = { jvm = [], game = [] },  -- argumentos extras
}
```

Execução no núcleo (mecânica estável): baixar `files`/`libraries` (verificando
hashes) → mesclar `version_json`/`inherits_from` sobre o JSON base → aplicar
`main_class`/`args`/classpath → rodar `processors` com a JVM gerenciada → lançar.

Estratégias (no `.f`):
- **Fabric/Quilt:** `loader_plan` devolve o `version_json` do endpoint de profile
  (já contém `inheritsFrom`); `files`/`processors` vazios.
- **Forge/NeoForge:** `loader_plan` lê `install_profile.json`/`version.json` e
  devolve `libraries`, `processors` e `data` como dados; o host executa.

### 6.4 Capacidade `runtime` (JVM)

```lua
function runtime_versions(ctx) -> [runtime] end  -- obrigatória
```

- `ctx`: `os: string` (`windows`/`linux`/`macos`), `arch: string`,
  `major: number`.
- Retorno:
  `[ { id, version, os, arch, url, sha256?, size?, archive = "zip"|"tar.gz" } ]`.
- O host baixa, verifica, extrai e escolhe o `java` resultante. O driver não
  executa nada.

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
  "asset_index": {"id": "26.4", "url": "..."}
}
```

- O driver já filtra `rules` (libraries/args inaplicáveis não entram no plano)
  e achata args (strings e `{rules, value}`). O host substitui placeholders
  (`${classpath}`, `${auth_player_name}` etc.), baixa/verifica tudo, extrai
  natives do classifier do SO e lança.

## 7. Exemplo mínimo

```lua
// example.f
function meta()
  return { api = 1, id = "example", name = "Example",
           kinds = ["mod"], capabilities = ["source"] }
end

function search(ctx)
  local res = http.request({
    method = "GET",
    url = "https://api.example.com/search",
    headers = { Accept = "application/json" },
    query = { q = ctx.query, limit = tostring(ctx.limit) },
  })
  if res.status != 200 then error("HTTP " .. tostring(res.status)) end
  local data = json.parse(res.body)
  local items = []
  for _, m in data.results do
    push(items, { id = tostring(m.id), name = m.title,
                  description = m.summary, kind = "mod" })
  end
  return { total = data.count, items = items }
end

function project(ctx) return { id = ctx.project_id, name = "" } end
function versions(ctx) return [] end
```

## 8. Implementação (Rust)

Módulo `crates/core/src/fogo/` (**implementado**):

```
mod.rs        # FogoModule: carrega código, expõe call("search", ctx)
lexer.rs      # tokens + posição (linha/coluna)
ast.rs        # nós (Expr, Stmt)
parser.rs     # recursive descent + Pratt para expressões
value.rs      # Value, truthiness, igualdade, conversões, Rc<RefCell> p/ list/map
interp.rs     # avaliador tree-walking + escopos + limites
stdlib.rs     # http/json/env/str/log/... (liga ao host Rust)
error.rs      # FogoError com linha/coluna
```

- Sem bytecode por enquanto; interpretação direta sobre o AST.
- `Value::Function` carrega `Rc` do AST + ambiente de captura (closures).
- Limites: passos máximos, profundidade de chamada, tamanho de string/lista e
  corpo de resposta HTTP; timeout opcional.
- Integração de rede: o builtin `http` usa um `HttpClient` injetado
  (`crates/core/src/http.rs`). Transporte padrão = `curl` do sistema
  (`CurlClient`, sem build scripts); `reqwest` bloqueante atrás da feature
  `reqwest`. O interpretador é síncrono; rodar em thread de job quando integrado
  à UI/async.

## 9. Integração no núcleo

Capacidade `source` (implementada) em `crates/core/src/sources/`:

```
mod.rs        # tipos normalizados + trait ModSource
runtime.rs    # FogoSource: envolve um FogoModule e implementa ModSource
```

Planejado, seguindo o mesmo padrão para as demais capacidades:

```
drivers/      # DriverRegistry: carrega .f embutidos + usuário, indexa por id/capacidade
loader.rs     # FogoLoader -> LoaderPlan (executado por loaders/)
runtime.rs    # FogoRuntime -> RuntimePlan (executado por java/)
```

- Drivers embutidos em `crates/core/assets/sources/*.f` (e futuros
  `assets/loaders/*.f`, `assets/runtimes/*.f`), incorporados com `include_str!`.
- Usuário: `<root>/sources/*.f` (e futuros `<root>/loaders/*.f`, ...); mesmo `id`
  sobrescreve o embutido — dá para corrigir/adicionar sem recompilar.
- Adaptadores convertem `Value` ↔ tipos normalizados, chamam a função e validam o
  resultado; planos são traduzidos para structs Rust e executados pelo núcleo.
- Erros de um driver não derrubam o app: viram erro daquela capacidade.

## 10. Regras para evoluir a linguagem

- **Drivers descrevem, não executam:** nada de FS/processos no `.f`; só HTTP/JSON
  e retorno de dados/planos.
- Manter **pequena**: qualquer coisa que possa ser feita com mapas/listas/funções
  não entra na linguagem.
- Compatibilidade: `meta().api` versiona o **contrato**, não a sintaxe. Mudanças
  de sintaxe exigem atualizar todos os drivers embutidos e documentar.
- Nada de classes, metatabelas, herança ou threads na v1.

# Capacidade `source` (conteúdo)

Funções que recebem `ctx` (mapa) e devolvem formatos normalizados.

## `search(ctx)`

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

## `project(ctx)`

`ctx`: `project_id: string`.
Retorno: `{ id, slug?, name, description?, icon?, downloads? }`.

## `versions(ctx)`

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

## `hash_lookup(ctx)` (opcional)

`ctx`: `sha1: string`.
Retorno: um **version** (como acima) ou `nil` se não encontrado. Usado para
identificar mods adicionados manualmente.

## `download(ctx)` (reservado — não chamado pelo host)

O host instala direto a partir de `files[].url` das versões retornadas por
`versions(ctx)`/`hash_lookup(ctx)`. Uma função `download(ctx)` declarada pelo
driver é **ignorada**; resolução de URL/CDN via driver não é suportada.

- **Shipped:** `modrinth.f` (`find/`) — implementa
  `search`/`project`/`versions`/`hash_lookup` (capacidade `source` via nomes
  granulares) + `network`, via API do Modrinth.

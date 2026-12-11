# Estrutura mínima

Todo driver começa por `meta()` e implementa as funções da(s) capacidade(s)
declarada(s) — detalhes dos contratos em [contratos/visao-geral.md](../contratos/visao-geral.md):

```lua
// exemplo.f (fonte mínima)
function meta()
  return { id = "example", name = "Example",
           kinds = ["mod"], capabilities = ["source"] }
end

function search(ctx)
  res = http.request({
    method = "GET",
    url = "https://api.example.com/search",
    headers = { Accept = "application/json" },
    query = { q = ctx.query, limit = tostring(ctx.limit) },
  })
  if res.status != 200 then error("HTTP " .. tostring(res.status)) end
  data = json.parse(res.body)
  items = []
  for _, m in data.results do
    push(items, { id = tostring(m.id), name = m.title,
                  description = m.summary, kind = "mod" })
  end
  return { total = data.count, items = items }
end

function project(ctx) return { id = ctx.project_id, name = "" } end
function versions(ctx) return [] end
```

- `ctx` carrega entradas já normalizadas pelo host (query, versão do jogo,
  SO/arquitetura etc., conforme a capacidade).
- O retorno é **sempre dado**: mapas/listas com os campos do contrato.
  Erros de HTTP viram `error("...")` — o host transforma em erro daquela
  capacidade, sem derrubar o app.
- Segredos nunca no `.f`: `env.get("FOGUEIRA_...")` (só esse prefixo).

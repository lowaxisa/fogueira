# Escrever drivers Fogo

## Estrutura mínima

Todo driver começa por `meta()` e implementa as funções da(s) capacidade(s)
declarada(s) — detalhes dos contratos em [contratos.md](contratos.md):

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

## Onde o destino do conteúdo é decidido

Quem sabe **onde instalar** é o driver do **loader da instância**
(`content_paths`, capacidade `loader`): mods, texturas, shaders e datapacks
têm pastas por loader. A fonte só sabe buscar/baixar; o núcleo pergunta ao
loader da instância e coloca o arquivo no destino retornado. A função é
obrigatória no driver dono da instância (incl. o init vanilla); sem ela ou
sem um dos quatro campos, instalar/listar conteúdo é erro — o núcleo não
tem padrão hardcoded de reserva.

## Armadilhas conhecidas (aprendidas em produção)

- **Sem `local`:** atribuição declara no escopo atual (`x = ...`);
  `local` nem é palavra-chave. A linguagem é mistura Lua/Python:
  `if`/`elseif`/`else` com fechamentos `end` estilo Lua.
- **Não existe `~=`** (desigualdade Lua): use `!=`. O lexer rejeita `~`.
- **Índices de lista são base 0**: `parts[0]` é o primeiro; índice fora do
  alcance é erro em runtime (`índice N fora dos limites (len=M)`).
- **`type(x)`** devolve `"string"`, `"number"`, `"boolean"`, `"list"`,
  `"map"`, `"function"` ou `"nil"`.
- **BOM UTF-8** no início do arquivo é tolerado (editors do Windows às vezes
  gravam BOM); mesmo assim prefira gravar `.f` sem BOM.
- **Iterar mapas:** use `keys(mapa)` + acesso `mapa[chave]` (a ordem não é
  garantida).
- **Zip/binários:** corpos de `http.request` são texto — para ler JSON dentro
  de zip use `archive.json_at(url, entrada)` (baixa os bytes no host).
- **Loops grandes:** o interpretador tem limites de passos/recursão; faça o
  trabalho pesado (download/hash/extração) no host, via plano.

## Drivers default e o boot

Os `.f` do projeto ficam em `crates/core/assets/drivers/` no repositório
(os JSONs de idioma, em `crates/base/assets/languages/`), mas
**nada vem embutido no runtime**: na primeira execução, o boot escreve os
arquivos default daquela versão do build em `<raiz>/drivers/`
(`find/`, `load/`, `root/`) — qualquer arquivo que faltar
é recriado no próximo boot (nunca sobrescreve os do usuário já existentes;
a tela Configurações tem "Forçar recriação dos drivers padrão" para quem
quer sobrescrever). A partir daí o registro só lê do disco. A mesma regra
vale para os JSONs de idioma semeados em `languages/` — padrão/embutido
sempre vira arquivo em disco. As configurações são **por usuário**
(`users/<owner>/settings.json`) e não são semeadas.

- Fontes: `drivers/find/modrinth.f`
- Loaders: `drivers/load/{vanilla,fabric,quilt,forge,neoforge}.f`
- Runtime: download em `drivers/find/temurin.f`; flags/detecção em
  `drivers/load/generic_runner.f` (meta `default = true`)
- Jogo: `drivers/find/mojang.f`
- Root/serviços: `drivers/root/{boot,routine}.f`; helpers exportados:
  `drivers/root/utils.f` (sem capacidade nenhuma)

Para usar rede no seu driver, declare a capacidade `network` no
`meta()` (libera `http`/`archive`). Para exportar uma função sua
para outros módulos chamarem (e vice-versa), use os builtins
diretos `function_export([...])` / `function_call` — nenhuma
capacidade libera o registro — ver `contratos.md` §6.7. Código avulso/
lib sua pode morar em `drivers/misc/` (o loader carimba a
capacidade `module` nela automaticamente: ignorada como driver
de domínio, acessível só pelo registro; declarar `module` em
qualquer pasta produz o mesmo efeito — ver `contratos.md` §6.8).

O usuário pode adicionar/editar esses `.f` direto na pasta de dados, sem
recompilar.

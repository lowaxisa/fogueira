# Fogo — sub-linguagem de drivers

O **Fogo** (`.f`) é a linguagem em que se escrevem os **drivers** do Fogueira:
tudo que varia no ecossistema Minecraft (fontes de conteúdo, loaders,
runtimes de JVM, manifesto do jogo) é descrito em Fogo; o núcleo Rust só
executa a mecânica estável (download, hash, extração, classpath, launch, UI).

> **Regra de ouro:** o driver **descreve**, o Rust **executa**. Driver `.f`
> nunca escreve em disco, extrai arquivos ou roda processos — só faz
> HTTP/JSON e devolve dados/planos declarativos. **Exceção consciente:**
> drivers da categoria `root` (serviços de background) recebem a API
> `fs` escopada à raiz de dados para tarefas de manutenção como
> migrações de formato — a regra vive no `.f`, o núcleo só expõe o
> mecanismo genérico (ver §6.6 em contratos.md).

## Capacidades

| Capacidade | Funções do driver | Drivers embutidos |
|------------|-------------------|-------------------|
| `source`   | `search`, `project`, `versions`, `hash_lookup`?, `download`? | `modrinth.f` |
| `loader`   | `loader_versions`, `loader_plan`, `content_paths`? | `fabric.f`, `quilt.f`, `forge.f`, `neoforge.f` |
| `runtime`  | `runtime_versions`, `runtime_flags`? | `temurin.f` |
| `game`     | `game_versions`, `game_plan` | `mojang.f` |
| `routines` | `start_on_start_on_start_on_boot(ctx)` (`boot.f`, todo boot), `routine(ctx)` (`routine.f`, a cada `routine_sleep_time` do meta) | `boot.f`, `routine.f` |

`meta()` é obrigatória em todo driver e declara `capabilities` (nomes
granulares como `search` implicam `source`, por compatibilidade).

## Índice desta pasta

- [sintaxe.md](sintaxe.md) — valores, léxico, gramática e semântica (§1–§4).
- [stdlib.md](stdlib.md) — biblioteca padrão do host (§5).
- [contratos.md](contratos.md) — contratos de API por capacidade (§6).
- [drivers.md](drivers.md) — como escrever um driver (exemplo + armadilhas).
- [implementacao.md](implementacao.md) — implementação Rust e integração (§8–§9).
- [evolucao.md](evolucao.md) — regras para evoluir a linguagem (§10).

A stdlib cresce **sob demanda**: quando um driver precisar de uma função
nova (ex.: `archive.json_at`), ela entra no host e é documentada aqui — não
há fase separada de “estender a linguagem”.

# 2026-12-09 — Limpeza e coerência (sem nomes no núcleo, i18n, modularização)

## Objetivo

Commit de limpeza: tirar todo hardcode de nome de driver do núcleo e da
GUI, traduzir 100% da UI (com seletor de idioma funcional), modularizar
godfiles e centralizar a documentação.

## O que foi feito

### Núcleo genérico por capacidade (sem saber nomes)

- **Seed centralizado:** as constantes `*_DRIVER` espalhadas viraram uma
  única tabela de empacotamento em `drivers.rs` (só caminhos de arquivo;
  nenhuma lógica depende deles).
- **Compat init sem nomes:** o id de dependência do loader agora é declarado
  pelo driver (`loader_dep_id`, novo contrato opcional); o limite de
  `pack_format` é declarado pelo driver do jogo (`pack_format_max`, novo).
  Removidos o mapa `fabricloader→fabric/...` e a tabela de pack formats do
  Rust (migrada para `mojang.f`).
- **Modpack genérico:** `loader_from_dependencies` tira o sufixo `-loader`
  de qualquer dependência (além de `minecraft`) e confirma o driver no
  registro — sem lista fixa de loaders.
- **Assets via plano:** `manifest.rs` (URL da Mojang duplicada no Rust) foi
  removido; o plano do driver `game` ganhou `objects_url` (modelo
  `{prefix}/{hash}`) e o filtro por trecho foi para `util.rs`.
  Fallback de Main-Class hardcoded removido do launch.
- Restam só **formatos públicos** no núcleo (nomes de arquivo de metadatas
  e do `.mrpack`, coordenadas Maven) — specs de arquivo, documentados como
  exceção consciente no PLAN/AGENTS.
- **Defaults semeados (regra única):** padrão/embutido = semeado no boot e
  em disco — drivers `.f`, idiomas **e configurações padrão**
  (`settings.json`, agora semeado por `boot::ensure_default_settings`).

### i18n completa

- Seletor de **idioma na página Configurações** (lista os `*.json` de
  `languages/`; vale ao salvar e recarrega as traduções na hora).
- Todas as strings da GUI (status/log das threads inclusos) e o progresso
  emitido pelo núcleo passaram a usar chaves dos JSONs (EN + pt-BR,
  ~225 chaves). Padrão sem `settings.json`: inglês.
- Defaults hardcoded removidos: versão inicial passa a ser a última
  release do driver do jogo; loader inicial, o primeiro driver `loader`
  do registro; pickers de loader/fonte/tipo leem `meta()` do registro.

### Modularização (sem godfiles)

- `app.rs` (1733 linhas) → `app/{mod,manage,play,fetch,content_jobs,update,view}.rs`.
- `http.rs` → `http/{mod,curl,reqwest}.rs`; downloads paralelos de
  libraries/assets deduplicados em `download_many` (`install.rs`).

### Docs centralizadas

- `PLAN.md` = fonte única (árvores reais §3.2/§3.3, custo de capacidades
  implementado, roadmap Fases 4/6/8 corrigido, convenções §9).
- `AGENTS.md` enxuto: sem status duplicado, invariantes atualizadas.
- `docs/FOGO/*`: contratos com `loader_dep_id`/`pack_format_max`/
  `objects_url`, `archive.json_at` na stdlib, §9 com o registro real.

## Verificação

`cargo check --workspace`, `cargo test --workspace` (34 testes, 1 ignorado
de rede) e `cargo check -p fogueira-core --features reqwest` verdes.

## Pendente

- Validação ao vivo de Forge/NeoForge (processors) e do Explorar.
- Atualizar instância importada de modpack; Fase 7 (skins/capas).

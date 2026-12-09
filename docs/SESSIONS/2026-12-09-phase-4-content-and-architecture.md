# 2026-12-09 — Fase 4: conteúdo, registro de drivers e seletor de loader

## Objetivo

Downloader de mods/shaders/modpacks (Fase 4) com a regra clara: a **fonte**
sabe buscar; o **driver do loader da instância** decide onde instalar.
Antes disso, corrigir um erro de arquitetura: o Rust conhecia fontes e
loaders pelo nome — o que viola o princípio do projeto.

## Correção arquitetural (registro genérico)

- Novo módulo `crates/core/src/drivers.rs`: registro único que carrega
  embutidos (como **dados**: id → fonte) + drivers do usuário em
  `<raiz>/{sources,loaders,runtimes,games}/*.f` (sobrescrevem por `id` do
  `meta()`), expondo só chamadas genéricas por nome de função do contrato.
- Adapters (`FogoSource`, `FogoLoader`, `FogoRuntime`, `FogoGame`) viraram
  finos sobre `&Driver` — removidos todos os construtores por nome
  (`::modrinth()`, `::fabric()`, `::temurin()`, `::mojang()`, `for_loader`).
- **Loader da instância é string opaca** `kind:version` (`LoaderRef` em
  `instance.rs`, sem enum de nomes; formato JSON compatível com o anterior).
  Nenhum `match` por fonte/loader em lugar nenhum: ids vêm dos dados
  (`meta()`/registro) e aparecem na UI a partir deles.
- Versões de loader agora vêm do **driver** (seletor com busca, como o de
  versões do jogo) — o usuário não precisa saber qual é a mais recente.

## Conteúdo (Fase 4)

- Contrato: `content_paths(ctx)` opcional na capacidade `loader`
  (adicionado a `FOGO/contratos.md` §6.3 e aos quatro drivers; sem a função,
  padrões vanilla).
- Core `content/`: `install_content_file` (destino decidido pelo driver do
  loader da instância) e `install_modpack` (`.mrpack`: índice, arquivos por
  URL com SHA-1, `overrides/`/`client-overrides/`, loader/MC vindos das
  dependências; cria a instância).
- GUI **Explorar**: fonte (drivers `source` do registro) + tipo
  (mod/textura/shader/datapack/modpack) + busca; versões filtradas pela
  instância (MC + loader); **Instalar** em background (progresso no
  console/log/status). Modpack cria instância nova.
- Console: linhas repetidas consecutivas são deduplicadas na tela
  (o arquivo continua completo) — fim do spam `GL_INVALID_VALUE`.

## Documentação da linguagem

`docs/FOGO.md` virou índice; a especificação foi dividida em
`docs/FOGO/` (`README`, `sintaxe`, `stdlib`, `contratos`, `drivers`,
`implementacao`, `evolucao`) — incluindo as armadilhas reais encontradas
(sem `~=`, índices base 0, BOM tolerado, `archive.json_at`).

## Pendente

- Fase 5 (gestão de conteúdo instalado) e demais fases do roadmap.
- Validação ao vivo de Forge/NeoForge reais (processors) e do Explorar
  contra as APIs reais.

## Ajuste de linguagem (correção do autor)

Removida a palavra-chave `local` do Fogo (lexer/parser/AST/interp): atribuição
declara no escopo atual; `if`/`elif`/`else` com `end` (mistura Lua/Python)
seguem. Todos os drivers embutidos foram reescritos sem `local` e a
documentação (`docs/FOGO/sintaxe.md`, `drivers.md`) foi alinhada.

## Fase 5 — gestão de conteúdo instalado

- Página **Conteúdo**: scan dos diretórios do loader (mods/texturas/
  shaders/datapacks) com metadados lidos dos jars/zips (`fabric.mod.json`,
  `quilt.mod.json`, `mods.toml`/`neoforge.mods.toml`, `pack.mcmeta`),
  faixas de versão estilo Maven (`content/version_range.rs`).
- Operações por item: **alternar** (`.disabled` + índice), **excluir**
  (arquivo + índice) e **atualizar** (consulta a fonte pela versão nova
  compatível, baixa, remove a antiga, atualiza o índice).
- Índice de proveniência por instância (`.fogueira-content.json`), gravado
  ao instalar pelo Explorar.
- **Inicialização compatível** no Jogar: desativa mods incompatíveis com
  MC/loader/dependências (e packs novos demais) antes do spawn.
- Bug real corrigido no caminho: o profile do Fabric usa libraries
  **planas** (`url` base Maven + `sha1` no topo), não `downloads.artifact` —
  sem isso nenhum jar do loader baixava (`ClassNotFoundException` do Knot).

## Boot semeia tudo (nada embutido no runtime)

Correção importante: o registro deixou de ler drivers embutidos. O boot
(`boot::ensure_defaults`) escreve os `.f` default daquela versão do build
em `sources/`, `loaders/`, `runtimes/`, `games/` **só onde faltarem**; o
registro só lê do disco e assume que estão lá. Idem para idiomas:
pasta `languages/` com `english.json` (padrão) e `portuguese-brazil.json`,
semeados no boot; `settings.language` escolhe (nomes legados normalizados).
A GUI usa o dicionário via `tr()`/`tr_repl()` nas strings de UI
(mensagens operacionais/logs seguem em pt-BR por ora).

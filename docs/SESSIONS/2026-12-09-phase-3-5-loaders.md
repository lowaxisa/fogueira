# 2026-12-09 — Fase 3.5: drivers de instalação (Fabric/Forge/Quilt/NeoForge)

## Objetivo

Adicionar os drivers `.f` para as instalações diferentes do Minecraft
vanilla (Fabric, Quilt, Forge, NeoForge), antes da Fase 4 — e remover a
antiga "Fase -1": a stdlib do Fogo cresce **sob demanda** quando um driver
precisar, sem fase separada de evolução da linguagem.

## O que foi feito

- **Stdlib:** novo namespace `archive` com `archive.json_at(url, entrada)`
  (baixa e lê um JSON dentro de um zip) — necessário para os instaladores
  Forge/NeoForge. O lexer passou a tolerar BOM UTF-8 no início do arquivo.
- **Drivers** (`crates/core/assets/loaders/`):
  - `fabric.f` / `quilt.f`: versões + profile JSON → plano, com libraries
    filtradas por `rules` (mesmo helper do `mojang.f`);
  - `forge.f`: promoções → installer zip → `install_profile.json` +
    `version.json` via `archive.json_at` → libraries/processors/data;
  - `neoforge.f`: idem, com versões raspadas do `maven-metadata.xml`.
- **Core `loaders/`:** `FogoLoader` (capacidade `loader`), structs
  `LoaderPlan`/`LoaderLibrary`/`LoaderFile`/`LoaderProcessor` e executor
  (`plan.rs`): baixa libraries/files, roda `processors` (lado client) com a
  JVM gerenciada — Main-Class lido do manifesto do jar, classpath por
  path Maven, args com `{libraries}`/`{minecraft}`/`{data}` substituídos.
- **Launch:** merge do plano (libraries entram no classpath, `main_class`
  sobrescreve, args jvm/game são acrescentados).
- **GUI:** campo `Loader (ex.: fabric:0.16.0)` ao criar e ao editar a
  instância (parse em `instance::Loader::parse`); o Jogar monta/executa o
  plano em background como o restante da instalação.
- **Plano:** Fase -1 removida (stdlib sob demanda); DoD das Fases 1–2
  marcados como validados (mundo criado e executado pelo usuário); Fase 3
  e 3.5 marcadas como implementadas.

## Decisões/armadilhas

- Índices de lista no Fogo são **base 0** (`list.get(idx)` direto) — `parts[4]`
  em lista de 4 itens quebra em runtime; corrigido nos drivers.
- Arquivos `.f` gravados via PowerShell podem ganhar **BOM UTF-8**; o lexer
  agora ignora BOM inicial (e os arquivos foram regravados sem BOM).
- Processors: o jar principal roda pela `Main-Class` do manifesto; entradas
  de classpath/files são caminhos Maven relativos a `libraries/`.

## Pendente

- Validação ao vivo de uma instância Forge/NeoForge real (processors com
  jars reais) — coberto aqui só por testes com mocks.
- Fase 4: `DriverRegistry` + GUI Explorar/instalar conteúdo.

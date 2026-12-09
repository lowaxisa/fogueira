# 2026-12-09 — Fases 1–2: vanilla, JVM e driver `game`

## Objetivo

Instalar e jogar o Minecraft vanilla (offline) e automatizar a JVM por
desempenho máximo — com o **driver sabendo como instalar**, não o Rust.

## O que foi feito

### Vanilla (Fase 1)

- Novo módulo `minecraft/`:
  - `manifest.rs` — manifesto v2 da Mojang (modelos serde + busca por trecho
    para o seletor de versões);
  - `game.rs` — driver `game` (`mojang.f`) + `GamePlan` normalizado;
  - `install.rs` — execução do plano: client jar, libraries e assets com
    SHA-1, downloads em **paralelo** (8 workers) com progresso;
  - `launch.rs` — classpath, args jvm/game (placeholders substituídos) e
    spawn com streaming de stdout/stderr.
- **`mojang.f`** (capacidade `game`): busca manifesto/JSON da versão na
  Mojang, filtra `rules` por SO/arquitetura e devolve o plano pronto
  (client, libraries + classifiers/natives, asset index, args achatados).
- Avaliação de `rules` e extração de **natives** (classifiers) para dentro da
  instância, de forma idempotente (marcador por library).
- Cache global de versões (`versions/<id>/`, **máx. 3**, expulsa as antigas):
  a instância **copia** plano + jar do cache para si
  (`users/<owner>/instances/<uuid>/versions/<id>/`), então usar Fabric numa
  instância não altera as outras e várias instâncias na mesma versão são
  rápidas. Libraries/assets continuam caches compartilhados.

### JVM (Fase 2)

- Driver `runtime` **`temurin.f`** (API Adoptium) + `FogoRuntime`.
- `java/manager.rs`: seleciona por `javaVersion.majorVersion`, baixa,
  verifica SHA-256, extrai (zip/tar.gz) em `java/<major>/<runtime>/` e
  devolve o executável — idempotente.
- Flags de GC estilo Aikar no launch (`-Xms`=`-Xmx` + G1GC), com memória
  própria por instância.
- Preferência de provedor (`settings.java_provider`) e overrides
  (`settings.java_override`, `instance.java_path`).
- Instalação/JVM rodam em **background** (thread + canal + tick), sem travar
  a janela; curl com timeouts curtos, guarda de velocidade e retry.

## Decisões

- O **driver `game`** sabe como instalar (contrato em `FOGO.md` §6.5); o núcleo
  só executa. Endpoints/formato mudam no `.f`, sem recompilar.
- Bugs reais encontrados via log e corrigidos: `latest` do manifesto é objeto
  (não string); curl sem `-L` baixava vazio no redirecionamento do Adoptium;
  flag `G1RSetUpdatingBufferSize` removida dos JDKs novos matava o JVM.

## Pendente

- DoD das Fases 1–2: validação end-to-end (abrir um mundo real) registrada no
  `PLAN.md`.
- Fase 3 (loaders) e o restante do roadmap.

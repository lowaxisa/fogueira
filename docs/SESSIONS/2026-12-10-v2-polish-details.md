# 2026-12-10 — Polimento pré-push da v2 (auditoria contra o RULES.md)

## Objetivo

Antes do push da v2 (`main` + tag `v2`), auditar o projeto inteiro
contra o `RULES.md`, corrigir as ressalvas encontradas (decididas
card a card pelo usuário) e commitar o polimento.

## Auditoria (leitura completa + 2 subagentes)

Sem violação estrutural: sem branching por nome de driver/loader/
idioma no Rust de produção, core sem GUI, sem migração no Rust,
sem flags/majors de Java no Rust, 9 idiomas em paridade (310
chaves), nenhum arquivo >800 linhas. Ressalvas menores encontradas:

1. Diagnósticos hardcoded (EN em `error.rs`, PT em `http/*` e
   `fogo/*`) vazando ao usuário via `{error}`.
2. `"custom"` em inglês e kinds em inglês na UI traduzida.
3. Roteamento de severidade do log por prefixo `ERRO`/`ERROR`
   (funciona só em 3/9 idiomas).
4. Namespace `register` pré-instalado (`function_export` inerte) —
   desvio literal do "nem é instalado".
5. `err_default` lendo JSON embutido em runtime + fallback por
   ordem da tabela de seed.
6. `-cp`/classpath/main auto-injetados no `launch.rs`; esquema
   legado `1.8`→8 no Rust; `ContentPaths::default()` hardcoded.
7. Drift de doc: árvore do PLAN §3.2 sem 3 arquivos;
   `contratos.md` sem `mojang`/`temurin`/`generic_runner`.
8. ~55 nomes de função de teste em português.
9. 8/9 JSONs omitindo `meta.default` (implícito `false`).

## Decisões (usuário, por cards)

Máximo nas 11 ressalvas: traduzir tudo via `Text`; corrigir os
dois vazamentos EN; remover a heurística de log; **gating estrito**
do `register`; `err_default` via disco/meta; `-cp` e major `1.8`→8
movidos pros drivers; sem fallback de `ContentPaths`; docs completas;
testes renomeados; `default: false` explícito.

## O que foi feito

- **i18n de diagnósticos:** +95 variantes `Text` (`core.error.*`,
  `core.log.*`, `log.panic`) nos 9 JSONs (405 chaves em paridade);
  `error.rs`/`fogo/error.rs` com `Display` localizado via
  `tr_default` (idioma padrão descoberto em disco, fallback embutido
  estrito pelo meta); todos os sites de `http/*`, `fogo/*` e os logs
  do registro convertidos; rótulos `ctx` viraram identificadores
  puros (a prosa mora no template localizado). `thiserror` removido
  (Display manual). `err_default` resolve o padrão do disco.
- **`register` estrito:** `FogoModule::probe_meta` sonda o `meta()`
  (só a declaração, builtins puros) **antes** do topo; `ModuleGates`
  instala `register`/`network`/super API/visão Java por presença.
  Sem `register`, `function_export` no topo derruba o load.
- **Lançamento:** trio `-cp ${classpath} <main>` declarado pelos
  drivers `load` (`vanilla`/`fabric`/`quilt`/`forge`/`neoforge`
  incluem `append_classpath_main`); `launch.rs` só substitui
  placeholders (ordem: args do jogo → flags runtime/instância →
  args do loader). `generic_runner.f` ganhou `java_major(ctx)`
  (esquema `1.8`→8 no `.f`); `content_paths` obrigatório (erro sem
  os quatro campos; sem fallback no núcleo).
- **GUI:** `"custom"` → `Text::AccountUuidCustom`, kinds via
  `Text::ExploreKind*`, log sem roteamento por prefixo.
- **Docs:** árvore do PLAN §3.2 completa; `contratos.md` com
  `mojang`/`temurin`/`generic_runner` + contratos novos (trio,
  `java_major`, `content_paths` obrigatório, gating estrito);
  `RULES.md`/`AGENTS.md` atualizados; 55 testes renomeados p/ inglês.

## Verificação

`cargo check/test/clippy/fmt --check` verdes (checkpoint por fase);
build limpo via `build.ps1` (Windows+Linux) antes do teste manual.

## Próximos passos

- Teste manual do usuário nos binários de `dist/`; OK → push de
  `main` + tag `v2` (local, movida para este commit).

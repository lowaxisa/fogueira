# 2026-12-10 — Confirmação, atualizações, drivers/, settings por usuário

## Objetivo

Lote de correções e melhorias pedido pelo usuário sobre a 0.1.0:

1. Exclusão com confirmação.
2. Botão Atualizar só quando houver versão nova (checagem ao montar a lista).
3. Jogar seguro quebrado.
4. Argumentos Java editáveis por instância; remover args fixos do Rust.
5. Drivers unificados numa pasta `drivers/` (core + raiz portátil).
6. Remover fases desatualizadas do PLAN.
7. UUID fora da Home; toggle só em Contas, desliga ao sair da página.
8. Configurações: forçar recriação dos drivers padrão.
9. Configurações globais → por usuário.
10. Rodapé de tamanho fixo (1 linha).
11. Remover `api = 1` do `meta()`.
12. Paginação no Explorar (1/5…), com reset em nova busca/saída/troca de categoria.

## O que foi feito

- **Confirmação de exclusão**: botões Excluir (conta, instância, conteúdo)
  só preenchem `pending_delete`; a tela `ui/confirm.rs` (Confirmar/Cancelar)
  substitui a página enquanto pendente; trocar de página cancela.
- **Atualizar condicional**: novo job `spawn_content_update_check` roda ao
  terminar cada scan da lista (init/refresh/pós-toggle/pós-install); guarda
  `content_updates[chave] = version_id novo` via
  `sources::outdated_candidate` (mais nova por `date_published`/`version_number`
  declarados pela fonte — campos normalizados novos no contrato `source`).
  O botão "Atualizar" e o selo "desatualizado" só renderizam com entrada no
  mapa. O install da atualização re-checa pelo mesmo helper e, no fim,
  recarrega a lista (antes `installed_content` ficava stale após install).
- **Jogar seguro (`content/compat.rs`) reescrito, conservador**:
  registro ilegível ou loader sem `loader_dep_id()` ⇒ **nada** é desativado
  (antes: dep no loader virava "ausente" e desativava a biblioteca);
  match case-insensitive; mod habilitado sem id legível ⇒ ausência não é
  cobrada; passes em ponto fixo (cascata no mesmo Jogar); erro de
  rename/set_enabled num item não aborta os demais; Forge respeita
  `mandatory = false` e dep sem range vale `*`. Faixas: `~`, `^`, vírgula
  (`>=1.20,<1.21`), `[1.20.1]` em `version_range.rs`.
- **Args Java**: `java/manager.rs::flags_for` (Aikar fixo no Rust) **removido**.
  Nova função opcional `runtime_flags(ctx)` do contrato `runtime`
  (`ctx = {major, memory_mb}`; marcadores `{memory_mb}`/`{major}`
  substituídos pelo host); `temurin.f` declara a política Aikar + heap.
  `java::java_flags()` resolve pelo driver do provedor escolhido (falha ⇒
  nenhuma flag, nunca erro). `Instance.java_args` (novo campo serde) é
  editável na edição da instância (espaços separam) e aplicado depois das
  flags do driver. Placeholders mecânicos (`-cp`, `${classpath}`…) seguem
  no host (execução estável, não política).
- **Drivers em `drivers/`**: `git mv` de `crates/core/assets/{sources,
  loaders,runtimes,games}` para `assets/drivers/…`; raiz de dados passa a
  usar `<root>/drivers/{sources,loaders,runtimes,games}/` (registro e seed);
  bootstrap portátil cria as subpastas sob `drivers/`. Pastas antigas no
  topo da raiz são ignoradas (defaults re-semeados em `drivers/`).
- **`api` removido**: campo `Driver.api`/`SourceMeta.api`, leitura do
  `meta()`, `api = 1` dos 7 `.f` shipped + driver de teste, e docs.
- **Settings por usuário**: `Settings::load_for/save_for(paths, owner)` em
  `users/<owner>/settings.json` (`owner=None` = legado `<root>/settings.json`,
  só pré-cadastro; migra na criação da 1ª conta e some da raiz — nunca vaza
  para contas seguintes). Trocar de usuário recarrega settings+idioma+drafts
  (`reload_settings_for_active`). Boot não semeia mais settings. Teste novo
  de isolamento em `settings.rs`. Núcleo localiza erros pelo idioma do
  usuário ativo (`languages::current_language`).
- **UUID**: Home e log de boot sem UUID; página Conta mostra UUID só com o
  toggle Mostrar/Ocultar (estado `show_uuid` zera ao navegar para outra página).
- **Recriar drivers padrão**: Configurações ganhou o botão
  (`drivers::force_default_drivers` sobrescreve só os 7 arquivos shipped;
  extras do usuário intactos) + reload do registro.
- **Rodapé fixo**: altura `Fixed(36)` e truncagem em 1 linha
  (`view.rs::one_line`) em vez de crescer com mensagens longas.
- **Paginação do Explorar**: `EXPLORE_PAGE_SIZE = 20` (limit/offset reais),
  `total` do resultado guardado, botões Anterior/Próxima + `atual/total`;
  offset zera em nova busca, troca de fonte/categoria, troca de instância
  e ao sair da página (`reset_explore`).
- **PLAN §8**: fases 0–7/FINAL STEP removidas; §8 vira "Estado atual e
  próximos passos" (resumo do que funciona + pendências). §7 vira
  "Dependências atuais". Caminhos/`api`/settings atualizados em PLAN,
  FOGO (contratos/drivers/evolução/implementação/README), AGENTS e README.
- **i18n**: +19 chaves nos dois JSONs (292/292, paridade conferida):
  confirmação, UUID toggle, java_args, paginação, desatualizado,
  recriar drivers, checagem de updates, erro de compat sem loader.

## Decisões importantes

- `runtime_flags` é **opcional**: driver sem a função ⇒ sem flags extras
  (a política é do provedor; o núcleo não infere nada).
- A checagem de atualizações é **por identidade de versão declarada**
  (mais nova da fonte ≠ instalada), não comparação semântica do
  `version_number` do mod — é o que a fonte garante.
- Migração do settings legado acontece **uma única vez**, na criação da
  primeira conta, e remove o arquivo da raiz.
- `pack_format_max` do `mojang.f` **não** foi expandido (tabela atual é
  pequena mas correta; expandir de memória arriscaria desativar pack
  válido). Fica como melhoria futura com tabela conferida.

## Verificação

- `cargo check --workspace`, `cargo test --workspace`
  (**45 passed**, 2 live/network ignorados), fmt/clippy na tarefa final.

## Próximos passos

- Os do PLAN §8 ("Próximos passos"): atualizar instância de modpack,
  validar Forge/NeoForge ao vivo, temas/instalador, CLI de testes.

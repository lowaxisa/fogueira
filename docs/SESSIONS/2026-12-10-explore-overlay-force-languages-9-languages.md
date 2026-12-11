# 2026-12-10 — Overlay no Explorar, reescrita forçada de idiomas, 9 idiomas

> **Nota de correção (mesma data, sessão seguinte):** o registro fixo de
> idiomas descrito abaixo (`Language::ALL` etc.) **foi removido** — os
> idiomas passaram a ser descobertos do disco pelo `meta` de cada JSON,
> sem nenhum nome conhecido pelo núcleo. Ver
> `2026-12-10-prerelease-routines-languages-mojang.md`. O overlay no
> Explorar, o botão de reescrita forçada e as traduções valem como estão.

Polimento para a 0.1.1 (versão já em `Cargo.toml`): três detalhes que
ficaram na release 0.1.0.

## Objetivo

1. A página **Explorar** não mostrava o overlay de criar instância (só
   Home/Conteúdo mostravam), então dava para buscar sem destino e só
   falhar ao instalar.
2. Faltava um botão em Configurações para **forçar a reescrita dos JSONs
   de idioma padrão** (espelho do já existente "Forçar recriação dos
   drivers padrão").
3. Ampliar os idiomas suportados de 2 (EN + pt-BR) para **9**, sem encher
   a pasta: só as línguas mundiais mais usadas.

## O que foi feito

- **Overlay no Explorar** (`crates/gui/src/app/view.rs`): `Page::Explore`
  entrou no mesmo ramo de Home/Content — sem usuário ativo ou sem nenhuma
  instância, a janela escura (`MsgCreateInstanceOverlay`) substitui a
  página. A infraestrutura de fallback do Explorar (dica inline de
  destino, busca sem filtro, erro ao instalar sem instância) fica como
  defesa em profundidade, mas deixa de ser o caminho visível.
- **Forçar reescrita das linguagens padrão**:
  - Core (`crates/core/src/languages.rs`): `ensure_language_files`
    refatorado para `write_language_files(paths, overwrite)`, espelhando
    `drivers.rs`; nova `force_default_languages(paths)` pública
    (sobrescreve só os shipped, extras intactos, retorna a contagem).
  - GUI: `Message::ForceRecreateLanguages` + botão/dica em
    `ui/settings.rs` + handler em `app/update.rs` que chama o core,
    **recarrega o dicionário do idioma ativo** (`dictionary(...)`) para
    valer na hora e reporta sucesso/falha no rodapé (`say`).
  - i18n: 4 chaves novas nos 9 JSONs — `settings.force_languages`,
    `settings.force_languages_hint`, `msg.languages_recreated`,
    `msg.recreate_languages_failed` (+ variantes `Text` e mappings).
- **9 idiomas** no total. Novos: **espanhol** (`spanish`), **alemão**
  (`german`), **francês** (`french`), **russo** (`russian`), **japonês**
  (`japanese`), **chinês simplificado** (`chinese-simplified`) e **árabe**
  (`arabic`) — além de inglês (base) e pt-BR. Cada um com os 300 textos
  traduzidos (placeholders `{...}` preservados); registro em
  `Language::ALL`/`id()`/`display_name()`/`from_id()` (aliases `es`, `de`,
  `fr`, `ru`, `ja`, `zh`/`zh-cn`/`zh-hans`, `ar`, ...), `include_str!` +
  `DEFAULT_FILES` — o seletor de idioma não muda (itera `ALL`).
- **Testes novos** em `languages.rs`: paridade total entre os 9 JSONs
  embutidos (mesmos conjuntos de chaves, valores não vazios, mesmos
  placeholders — a ordem pode variar, ex.: japonês) e o ciclo
  boot-não-sobrescreve vs. force-reescreve-só-os-padrão (extra do usuário
  intacto).

## Decisões importantes

- Overlay segue o padrão já existente (sem widget modal nem estado novo):
  trocar o `matches!` é suficiente; pickers/confirmação continuam com
  prioridade maior que o overlay na cadeia de `view()`.
- A reescrita forçada de idiomas **recarrega o dicionário na hora**
  (diferente dos drivers, que só recarregam o registro): sem isso, um
  JSON corrigido no disco só valeria no próximo boot.
- Os 7 idiomas escolhidos cobrem os grandes blocos de jogadores/falantes
  (ES-América Latina/Espanha, DE, FR, RU, JA, ZH, AR) sem transformar
  `languages/` numa lista infinita; adicionar outro depois é só repetir
  o mesmo ritual (arquivo + variante + seed) — o teste de paridade cobra.

## Verificação

- Script de paridade: 9 arquivos × 300 chaves, 0 faltando/sobrando,
  placeholders idênticos em todos.
- `cargo fmt --all`, `cargo check --workspace`,
  `cargo test --workspace` (27 testes no core, incl. os 2 novos) e
  `cargo clippy --workspace --all-targets` — tudo verde.

## Próximos passos

- Revisão nativa das traduções novas (qualidade fina de wording) antes
  da release 0.1.1.
- Nada commitado: a árvore já tinha o restante do polimento 0.1.1 não
  commitado; os commits ficam para quando o usuário fechar a versão.

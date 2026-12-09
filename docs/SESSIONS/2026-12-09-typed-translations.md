# 2026-12-09 — Textos tipados: JSON é a base, enum é a API

## Objetivo

Corrigir o seletor de idioma (mudar não alterava de imediato) e tipar os
textos: nada de chave string solta espalhada pelo código.

## Decisão

- **Os JSONs continuam sendo a base** (`assets/languages/*.json`, semeados
  no boot como antes). O núcleo lê os arquivos e os **converte** para
  `HashMap<languages::Text, String>` por idioma (com fallback pt → EN).
- Cada variante de `Text` é nomeada em inglês pelo local de uso
  (`ConsoleLogFile`, `MsgJavaSearching`, ...) e guarda sua chave
  (`Text::key` / `Text::from_key` fazem a conversão nos dois sentidos).
- `Language` (enum) tem `id` (arquivo + persistência), `display_name`,
  `from_id` (aliases legados) e `matches_search`.

## UI

- Seletor estilo Minecraft (`ui/language_picker.rs`): busca + lista
  rolável de `Language::ALL`; clicar aplica **na hora** (persiste o id em
  `settings.json`, reconverte o mapa e fecha o seletor).
- Botão em Configurações abre o seletor mostrando o idioma atual.

## Pendente

- Commit desta mudança; validação ao vivo do Explorar/Forge (já pendente).

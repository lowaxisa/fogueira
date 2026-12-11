# 2026-12-11 — Explorar sob o mesmo overlay de mods não suportados

## O deslize

Com loader sem mods (meta `mods = false`, ex.: vanilla), a página
Conteúdo já ficava sob o overlay escuro `msg.mods_unsupported`,
mas a página **Explorar** não — dava pra buscar/instalar conteúdo
numa instância que não aceita mods.

## Correção

`crates/gui/src/app/view.rs`: a condição do overlay
`Text::MsgModsUnsupported` passou de `Page::Content` para
`matches!(state.page, Page::Content | Page::Explore)`, usando o
mesmo `loader_supports_mods` da instância selecionada (driver
efetivo via registro, nunca por nome). O texto já era genérico
("acessar este conteúdo"), sem mudança nos JSONs.

Documentado em `docs/ARCH.md` §6 (bullets Explorar/Conteúdo).
`cargo test --workspace` verde, zero warnings.

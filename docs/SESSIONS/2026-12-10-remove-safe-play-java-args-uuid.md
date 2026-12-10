# 2026-12-10 (2ª parte) — Sem Jogar seguro, sem memória no Rust, UUID regenerável

## Objetivo

Três pedidos do usuário sobre o lote anterior:

1. Remover o Jogar seguro.
2. Nenhum argumento Java deve viver no Rust — nem os de memória: tudo
   arg de driver, editável por instância.
3. UUID: adicionar regenerar + personalizado, **se** for aleatório por
   usuário (um determinístico seria só texto recriável do username).

## O que foi feito

- **Jogar seguro removido por completo**: botão/mensagem na GUI, ramo
  `safe` do pipeline de play, módulo `content/compat.rs` (arquivo apagado),
  contratos `loader_dep_id`/`pack_format_max` (drivers `.f`, adaptadores
  Rust e docs), textos i18n (`home.play_safe`, `home.hint_safe`,
  `msg.compat_*`, `core.error.compat_no_loader_driver`) e testes que só
  existiam pra ele. Scan/metadados/versão seguem (exibição e proveniência).
- **Memória fora do Rust**: removidos `Settings.memory_min/max_mb`
  (serde tolera arquivos antigos), `Instance.memory_max_mb`, slider de
  Configurações, campo de memória da edição e linha de memória da Home.
  `runtime_flags(ctx)` perdeu o `memory_mb`: o `temurin.f` declara heap
  literal (`-Xms2G`/`-Xmx2G`) + flags Aikar; o núcleo não substitui nem
  constrói nenhum argumento. Ajuste fino = `java_args` da instância.
  Dependência `md-5` removida do workspace (era só do UUID antigo).
- **UUID aleatório por usuário**: `Account` ganhou `player_uuid`
  (apresentado ao jogo); o `id` interno segue estável como dono de
  `users/<id>/` (instâncias/settings não órfam). Conta nova = id e
  player_uuid aleatórios (`Uuid::new_v4`); conta antiga sem o campo usa o
  próprio id. `accounts::offline_uuid` (MD5 `OfflinePlayer:<nome>`)
  removido. Página Conta (com o toggle ligado): botão **Regenerar** por
  usuário e campo **UUID personalizado** para o usuário ativo
  (`parse_player_uuid` aceita com/sem hífens; inválido ⇒ aviso).

## Decisões importantes

- Heap padrão do driver é `2G` literal (o antigo default de 2048 MiB);
  quem quer outro valor escreve `-Xmx4G` etc. nos argumentos da instância.
- Regenerar/personalizar muda só o UUID de jogo; mundos/saves existentes
  continuam acessíveis pela mesma instância (o jogo offline não valida o
  UUID contra o mundo).

## Verificação

- `cargo fmt`, `check/clippy --workspace --all-targets` limpos,
  `cargo test --workspace` verde, `cargo build --release -p fogueira`.

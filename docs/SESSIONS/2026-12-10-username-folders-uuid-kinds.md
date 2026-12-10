# 2026-12-10 (3ª parte) — Nome literal nas pastas, UUID v3/v4/personalizado, Conta enxuta

## Objetivo

1. Pasta do usuário (e settings/instâncias dela) pelo **nome literal**;
   UUID só para autenticação/identidade (ex.: servidor offline).
2. Geração de UUID: **padrão v4**, com opção de regenerar em **v3 ou v4**
   (o modo fica registrado na edição), mais UUID **personalizado**
   editável — para reusar o UUID em conta nova/recriada.
3. Página principal de usuários só com **Editar** e **Excluir**; na
   subpágina Editar, o UID fica escondido por `••••` atrás do toggle e
   censura ao sair dela.
4. Não permitir dois usuários com o mesmo nome.

## O que foi feito

- **Chave por nome**: `Paths::user_dir(user: &str)`,
  `Instance.owner: String`, `AccountStore.active: Option<String>`
  (username), settings por nome. O `id` interno da conta fica só como
  legado de migração. Migração no boot (`boot::migrate_legacy_user_dirs`,
  best-effort): renomeia `users/<uuid>/` → `users/<username>/`, reescreve
  `owner` nos `instance.json` e persiste `accounts.json` no formato novo
  (ativo normalizado na leitura também). Teste de migração no boot.
- **Geração v3/v4/custom**: `PlayerUuidKind {V3, V4 (default), Custom}`
  persistido em `uuid_kind`. `regenerate(V3)` = `offline_uuid(username)`
  (MD5 `OfflinePlayer:<nome>` restaurado; dependência `md-5` de volta);
  `regenerate(V4)` = aleatório; `set_player_uuid` marca `Custom`.
  Conta nova nasce v4.
- **GUI Conta enxuta**: lista = nome (+ marcador de ativo) + **Editar** +
  **Excluir**. Subpágina Editar (`account_edit_page`): voltar, ativar
  (se não for o ativo), "gerado pelo padrão vX/personalizado", UUID
  censurado com toggle Mostrar/Ocultar (zera ao sair da subpágina/página),
  botões **Regenerar v3**/**Regenerar v4** e campo de UUID personalizado
  (vale para o usuário em edição). Excluir segue com confirmação.
- **Nome duplicado recusado**: `AccountStore::username_taken` (sem
  distinguir caixa) usado na criação e em `add()` (retorna `false`);
  testes de duplicidade, normalização do ativo legado e v3/v4/custom.

## Verificação

- `cargo fmt`, `check/clippy --workspace --all-targets` limpos,
  `cargo test --workspace` verde, `cargo build --release -p fogueira`.

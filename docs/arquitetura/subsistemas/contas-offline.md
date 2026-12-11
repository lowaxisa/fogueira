# Contas offline

- Nome 3–16 chars `[A-Za-z0-9_]`, **único** entre as contas (sem distinguir
  caixa — é a chave das pastas, duplicado é recusado).
- Pasta/settings usam o **nome literal**: `users/<username>/settings.json`
  (configurações por usuário). Instâncias: ver
  [`instancias.md`](instancias.md). O UUID é só para o jogo/autenticação
  (ex.: servidor offline que usa o UUID como identidade do jogador).
- `player_uuid` (o `--uuid` do launch): **padrão v4** aleatório na criação;
  na subpágina de edição da conta dá para **regenerar em v3** (determinístico
  `OfflinePlayer:<nome>`, o clássico offline) **ou v4**, ou **definir um
  personalizado** (ex.: reusar o UUID de outra instalação/conta). O campo
  `uuid_kind` registra como o atual foi gerado. Contas antigas sem
  `player_uuid` usam o próprio `id` interno legado.
- No launch: `--username`, `--uuid` (com hífens), `--accessToken` (valor
  offline estável), `--userType legacy`, `--userProperties {}`.
- Persistência: `accounts.json` com conta ativa.

# 2026-12-10 (5ª parte) — UUID fora do log, overlay sem usuário, janela customizada, licenças sempre

## Objetivo

1. Corrigir os erros sérios da auditoria pré-lançamento.
2. UUID nunca no console/log: a geração só anuncia o tipo ("UUID v4
   gerado.").
3. Páginas por usuário sem conta ativa ganham janela escura por cima:
   "Crie um usuário e depois volte a esta página".
4. Home: Jogar some ao ser apertado; Parar visível só depois disso.
5. Janela sem botões do SO (fechar/maximizar/minimizar): tudo no header,
   ao lado do X.
6. `build.ps1` regenera sempre `LICENSES.md`, antes de compilar.

## O que foi feito

- **UUID fora do log**: `msg.uuid_regenerated` virou `UUID v{kind}
  gerado.` e `msg.uuid_custom_set` perdeu o `{uuid}` (EN+pt-BR) — nada
  de valor em status/console/log (o `say()` grava nos três). Bônus da
  mesma auditoria: o log do comando de lançamento (`play.rs`) ia com os
  args inteiros, incluindo o `--uuid` já substituído; agora valores
  UUID-like são mascarados (`redacted_args`, formato
  `••••••••-••••-…`) só no registro — o jogo continua recebendo o valor
  real. O toggle "mostrar UUID" da página Conta segue existindo (é
  exibição opt-in na tela, não log).
- **Overlay sem usuário**: páginas Home/Instances/Settings/Content sem
  conta ativa mostram janela escura (`Color::from_rgba(0,0,0,0.72)`,
  texto centrado) no lugar do conteúdo — chave nova
  `msg.create_user_overlay` (`Text::MsgCreateUserOverlay`), 295 chaves
  EN=pt-BR. Account nunca é coberta (é onde o usuário nasce);
  Explore/Console/About ficam livres (navegação pública não depende de
  conta).
- **Home Jogar/Parar**: um botão só por vez — `handle.is_some() ||
  install_rx.is_some()` mostra Parar; caso contrário, Jogar.
- **Janela customizada**: `decorations: false` (+ `min_size` 720×500) em
  `main.rs`; header ganha minimizar (`−`), maximizar/restaurar
  (`▢`/`❐`, estado em `App::window_maximized`) e fechar (`X`, já
  existia) via `iced::window::{minimize,toggle_maximize,get_latest}`;
  arrastar a janela pelo logo/título (`mouse_area` →
  `window::drag`).
- **`build.ps1`**: nova etapa `Update-Licenses` **incondicional** antes
  dos builds — `cargo metadata --format-version 1`, filtra membros do
  workspace e pacotes sem licença, ordena e regrava `LICENSES.md`
  (UTF-8 sem BOM, `\n`) no mesmo formato de antes.
- **Endurecimento (auditoria)**: `delete_user` aborta sem nome em
  memória/nome vazio (antes `user_dir("")` = `users/` e o
  `remove_dir_all` apagaria todos); falha ao remover a pasta agora é
  reportada em vez de "usuário excluído"; `safe_join_rel` (só
  componentes `Normal`) em libraries/files/classpath do plano de loader
  e nas libraries do jogo, e criação de pastas de outputs de processor
  só dentro da raiz/instância; `version_id` e `index.id` sanitizados
  (`sanitize_file_id`) nos caminhos de cache/instância/indexes (o id cru
  segue para o driver/mensagens); guarda `len(parts) < 3` no
  `neoforge.f`.

## Verificação

- `cargo fmt/clippy --workspace --all-targets` limpos;
  `cargo test --workspace` 47 passed (2 live ignorados).
- `./build.ps1`: `LICENSES.md` regenerado (488 entradas) e builds
  Windows+Linux x86_64 com `SHA256SUMS.txt` — ver saída da tarefa.

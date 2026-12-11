# 2026-12-10 (6ª parte) — Overlay por dependência (usuário/instância), arrastar pela barra inteira, F11 tela cheia

## Objetivo

1. Nem toda página pede só usuário: as que dependem de **instância**
   devem dizer "crie um usuário e depois uma instância".
2. Arrastar a janela pela barra do topo **inteira**.
3. Tela cheia pela tecla padrão **F11** (entra/sai, sem botão), escondendo
   os botões da janela enquanto ativa.

## O que foi feito

- **Overlay dividido** (`view.rs`): Home e Content são páginas de
  instância — sem usuário **ou** sem instância, janela escura com a
  chave nova `msg.create_instance_overlay` ("Crie um usuário e depois
  uma instância para acessar esta página."). Instances/Settings seguem
  só-usuário (`msg.create_user_overlay`). Total: 296 chaves EN=pt-BR.
- **Arrastar total**: o `mouse_area` de drag agora envolve a linha
  inteira do header (logo, título, espaço e botões); os botões capturam
  o próprio clique.
- **F11 fullscreen**: subscription de teclado (`on_key_press`) mapeia
  F11 → `Message::WindowToggleFullscreen`; o handler alterna
  `window::Mode::Fullscreen/Windowed` (`change_mode`) e o estado
  `window_fullscreen` faz o header esconder minimizar/maximizar/fechar
  em tela cheia. Sem botão de tela cheia (decisão do usuário).

## Verificação

- `cargo fmt/clippy --workspace --all-targets` limpos;
  `cargo test --workspace` 47 passed (2 live ignorados).
- `./build.ps1` com os artefatos finais em `dist/`.

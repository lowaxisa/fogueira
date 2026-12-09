# 2026-12-09 — GUI Iced, logs, cache e git

## Objetivo

Uma interface usável e depurável: backend novo, usuários/instâncias
completos (criar, editar, excluir), seletor de versões, log persistido e
exe único/portátil — com o histórico versionado.

## O que foi feito

- **Backend trocado: egui → Iced 0.13** (tema escuro, declarativo, sem
  webview). Layout: cabeçalho com logo + botão fechar (X), menu lateral com
  páginas (**Início, Instâncias, Conta, Configurações, Console**), rodapé de
  status. Fontes maiores; trocar de página fecha popups da anterior.
- **Código dividido em módulos:** `main.rs` (bootstrap/ícone),
  `app.rs` (estado/update/view) e `ui/{home, instances, account, settings,
  console, version_picker}.rs`.
- **Usuários escopados:** instâncias vivem em
  `users/<owner>/instances/`; criar/ativar/**excluir** usuário (apaga a pasta
  do usuário). Cada instância tem configs próprias (memória, Java, executável).
- **Instâncias:** criar, **editar** (nome, versão, memória, Java — botão
  Editar por linha) e **excluir** (botão Excluir por linha).
- **Seletor de versão:** popup com busca que filtra **ao digitar** por trecho
  contido no id (qualquer posição), alimentado pelo driver `game`.
- **Ícone procedural:** `fire_icon(size)` gera os pixels RGBA de uma chama;
  usado como ícone da janela e logo no cabeçalho.
- **Exe único/portátil:** fora de `fogueira/`, cria a pasta ao lado do exe
  (com `users/`, `java/`, `libraries/`, `assets/`, `versions/`, `cache/`,
  `logs/`), copia a si mesmo, reabre a cópia e apaga o original
  (`FOGUEIRA_NO_PORTABLE=1` desliga; `Paths::resolve` usa a pasta do exe).
- **Log de saída** (`crates/core/src/logging.rs`): arquivo por sessão
  (`logs/fogueira-<data-hora>.log`) + espelho contínuo `logs/fogueira.log`;
  página Console mostra o caminho e abre a pasta. **Limites:** máximo de
  **32 arquivos de sessão** (os mais antigos são apagados) e, se o total
  passar de **10 MB**, tudo é limpo na abertura. Panics também vão para o log.
- **Git:** repositório `fogueira` na branch **`main`**; primeiro commit
  `feat: first functional version`. Convenção documentada no `AGENTS.md` e no
  `PLAN.md` §9: Conventional Commits em inglês, uma mudança lógica por commit.

## Decisões

- Iced com subscription de tick (250 ms) para drenar console/instalação sem
  bloquear a UI; instalação e fetch de versões em threads com canal mpsc.
- Cache de versões vanilla limitado a 3 (ver sessão anterior); logs limitados
  a 32 arquivos / 10 MB.
- Docs passaram a ser organizadas também **por sessão** (este diretório).

## Próximo

Validar o DoD end-to-end (abrir um mundo) e seguir o roadmap no `PLAN.md`
(Fase 3: loaders).

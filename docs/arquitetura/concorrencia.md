# Modelo de concorrência

- **UI (iced):** thread principal; re-renderiza por mensagens/tick em dois
  ritmos — 250 ms com job ativo ou console pendente, 1000 ms ocioso
  (nunca `none`: as rotinas `root` seguem disparando no tick).
- **Jobs:** `std::thread` + `std::sync::mpsc` por operação (instalar, buscar,
  escanear...) — o Fogo é `Rc` (não-`Send`), então cada job monta seu
  `DriverRegistry`. Paralelismo interno de downloads usa `thread::scope`.
- **Sem runtime async próprio na GUI:** a feature `tokio` do iced existe só
  para o relógio (`iced::time::every`).
- **Comunicação:** canais `std::sync::mpsc` (`InstallEvent`/`ContentEvent`,
  receivers vários) drenados a cada `Tick`; o núcleo recebe progresso como
  `Fn(String)` já traduzido. O `pump_console` processa no máximo 500 linhas
  do console por tick e enfileira o excedente (`pending_console_lines`) para
  os ticks seguintes.

Downloads são sempre verificados por hash e idempotentes; async só na
borda de I/O, lógica pura em funções síncronas testáveis (mecanismo nesta
seção; convenções de código vivem no [`AGENTS.md`](../../AGENTS.md), que é o
dono único delas — aqui só o ponteiro).

# Workspace

```
fogueira/
├── Cargo.toml                workspace
├── AGENTS.md                 guia rápido (auto-carregado pelo opencode)
├── build.ps1                 build multiplataforma
├── rust-toolchain.toml       toolchain fixada
├── docs/                     arquitetura/, status/, FOGO/, linguagens/, build/ e SESSIONS/
├── crates/
│   ├── base/                 fogueira-base (lib: paths, erros, i18n, HTTP, logging)
│   ├── fogo/                 fogueira-fogo (lib: linguagem dos drivers)
│   ├── core/                 fogueira-core (lib de domínio, sem GUI)
│   └── gui/                  fogueira (bin, iced)
└── target/
```

O core é uma biblioteca pura. A GUI é uma casca fina que envia comandos e
recebe eventos do core. Uma futura CLI poderá reutilizar o core.

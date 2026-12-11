# 2026-12-11 — Correções de performance (parser/dicionário, I/O e GUI)

## Objetivo

Aplicar as correções de performance diagnosticadas na sessão anterior
(`2026-12-11-rules-audit-fixes-perf-diagnosis.md`), sem mudar contrato
nem comportamento observável — só custo: menos parses, menos leituras
repetidas e menos trabalho na thread da UI. Três agentes, por cluster
de arquivos (A1/A2/B), sobre a árvore na mesma tarefa.

## O que foi feito

### Cluster A1 — Fogo e i18n (`fogo/{parser,mod,stdlib}.rs`, `languages.rs`, `drivers.rs`)

A causa-raiz diagnosticada era o parser chamando `tr_default()` eager
em todo `expect`/entrada de mapa: cada chamada relia e re-parseava os
JSONs de idioma só para montar o rótulo de um erro que, no caminho de
sucesso, nunca aparece.

- **Parser com rótulos lazy:** `expect`/`expect_ident` agora recebem
  `impl FnOnce() -> String`; os rótulos localizados (`tr_default`) só
  são resolvidos no caminho de erro — zero consultas ao dicionário
  quando o parse tem sucesso.
- **Cache de dicionário por fingerprint:** `languages.rs` ganhou cache
  de dicionários por `(raiz, idioma)` (chaves distintas por raiz —
  testes com raiz temporária nunca se misturam) e cache da lista de
  idiomas por raiz, ambos validados por fingerprint **só de
  metadados** dos `languages/*.json` (nome, tamanho, mtime, via
  `read_dir`). Editar, criar, apagar ou forçar a reescrita de um JSON
  muda a impressão e a próxima leitura relê do disco. O dicionário
  padrão embutido virou `OnceLock` (parse único do fallback). Teste
  novo cobre a invalidação por edição (`dictionary_cache_picks_up_edited_file`).
- **Parse único por carga:** `FogoModule::parse_source` tokeniza+parseia
  uma vez; `probe_meta_from_program` (sonda do `meta()`) e
  `from_program_gated` (carga) consomem a mesma AST em `Driver::load` —
  a sonda continua **antes** de instalar namespaces e de rodar o topo
  (ordem de gating idêntica).
- **Memo de `archive.json_at`:** entrada única (última URL + bytes,
  `Rc`) por carga do módulo — chamadas consecutivas à mesma URL (ex.:
  o pareamento forge/neoforge) baixam uma vez.

### Cluster A2 — I/O do núcleo (`content/{metadata,index,mod}.rs`, `http/mod.rs`, `logging.rs`)

- **`read_mod_metadata` abre o zip uma vez:** as 4 sondas
  (`fabric.mod.json`, `quilt.mod.json`, `META-INF/mods.toml`,
  `META-INF/neoforge.mods.toml`) leem do mesmo `ZipArchive`, em vez de
  reabrir o jar por entrada.
- **`sha1_file` com buffer de 64 KiB** (de 8 KiB).
- **Log com `BufWriter`:** sessão e espelho com buffer de 64 KiB e
  flush a cada 64 linhas ou imediatamente em `ERROR` (a troca de
  sessão descarrega antes de fechar) — em vez de `flush()` por linha
  em 2 arquivos. A cauda não descarregada (até 63 linhas) se perde num
  crash: troca aceitável para log de depuração.
- **Índice de conteúdo em lote no modpack:** `record_install_many`
  (um load+save do `.fogueira-content.json`); `record_install` delega
  a ele com um item. Em `install_modpack`, as entradas são coletadas e
  gravadas uma vez no fim — e, se um arquivo falha no meio, o lote
  parcial já baixado é gravado antes de propagar o erro (mesma
  semântica de quando cada arquivo era registrado ao baixar).

### Cluster B — GUI (`app/{mod,play,update}.rs`)

- **`refresh_driver_infos` reusa o snapshot:** deriva `driver_infos`
  de `App.drivers` sem reler o disco na thread da UI (a navegação
  chamava a cada ida ao Explorar/picker); só carrega do disco quando
  não há snapshot. A recriação forçada dos drivers padrão
  (`ForceRecreateDrivers`) invalida o snapshot (`drivers = None`)
  antes do refresh — ponto único de frescor. **Trade-off:** `.f`
  editado à mão com o app rodando só entra após recriação forçada ou
  reinício.
- **Tick em dois ritmos:** `subscription` alterna 250 ms com job ativo
  (jogo rodando, canal de job aberto ou console pendente — ver
  `has_active_jobs`) e 1000 ms ocioso. Nunca `Subscription::none`:
  as rotinas periódicas dos drivers `root` continuam disparando
  (atraso de até 1 s aceitável frente ao sleep shipped de 30 s).
- **`App::log` deduplica antes do disco:** repetições suprimidas
  (< 50) retornam sem gravar no arquivo de log; só a linha que fecha
  o ciclo de repetições vai ao disco (comportamento anterior mantido
  para essa linha).
- **`pump_console` com teto por tick:** no máximo 500 linhas
  processadas por tick; o excedente fica em `pending_console_lines`
  (fila, processada primeiro no tick seguinte) — inundação do jogo
  não trava a thread da UI. A saída do jogo só é reportada quando a
  fila esvazia (o `try_wait` dos ticks seguintes re-reporta o mesmo
  código; ordem linha-a-linha preservada).

### Verificado e refutado (não corrigido)

- **"Hash duplo do jar da instância" — refutado por inspeção:** na
  cópia nova não existe hash pós-cópia; o hash sobre **cópia
  preexistente** é a checagem de integridade e foi mantido. Não houve
  correção aqui — o item não entra como fix desta sessão.

## Resultados medidos

Relatados pelos agentes implementadores (medição antes/depois):

- Testes `lib`: **37,6 s → 1,28 s**.
- Suítes de integração: **11–114 s → 0,27–2,08 s cada**.

## Verificação

- Workspace (`cargo test --workspace`): passou segundo os agentes
  implementadores; a confirmação do orquestrador é à parte.
- Documentação atualizada na mesma tarefa: `docs/PLAN.md` (§3.2
  árvore — política de flush do `logging.rs`; §3.4 concorrência —
  ritmos do tick e teto do `pump_console`; §5.6 conteúdo — zip aberto
  uma vez e índice em lote; §5.7 costura — parse único, rótulos lazy,
  cache de dicionário por fingerprint, memo de `archive.json_at` e
  reuso do snapshot da GUI).

## Deferred (explícito, não feito nesta sessão)

- **Cache de registro entre jobs:** cada job em background ainda
  reconstrói o `DriverRegistry` (3–5 cargas por Jogar) — agora
  baratas com o parse único + cache de dicionário, mas sem cache
  compartilhado entre jobs.
- **Cache em disco de `LoaderPlan`.**
- **Transporte curl streaming/pooled** (hoje: 1 processo + arquivos
  temp por request).
- **Checagem de updates em paralelo** (hoje sequencial por item).
- **Memoização do filtro dos pickers** (hoje filtra a lista inteira e
  renderiza com teto).

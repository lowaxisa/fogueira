# Limitações conhecidas (documentadas, não bloqueantes)

- Forge/NeoForge: executor de `processors` pronto, **sem validação ao
  vivo** contra installers reais — experimental. Tokens `{INSTALLER}`/
  `{ROOT}` e entradas `data` internas do installer (`/data/...`) ainda
  não resolvem (coordenadas `[g:a:v@ext]` já viram arquivo Maven).
- Hash fail-open residual onde o driver omite checksum: libraries/
  processors de loader e objetos de asset já presentes (mitigado em JVM
  nova, asset index, natives/client com hash). Sandbox Fogo sem
  allowlist de host/IP: driver `.f` é código do usuário (o curl já é
  restrito a http/https).
- Sandbox Fogo: symlink **pendente** (alvo inexistente) dentro da raiz
  escapa da checagem canônica do `fs` — conhecido, severidade baixa
  (exige link pré-plantado; `root` já tem poder total). Correção
  pós-lançamento (fora da rodada da modularização de 2026-12-11).
- Combinações de capacidades compõem por **união** (tabela única
  capacidade→namespace resolvida do `meta()`): `root`+`runtime`
  usa o `fs` gravável da raiz de dados (o read-only de `java/`
  fica subsumido); `module` continua só fora do domínio, sem
  revogar namespace das outras capacidades do mesmo `.f`.
- Atualizar instância importada de modpack quando o pack mudar.
- Seed nunca sobrescreve arquivo existente (exceto as recriações forçadas
  de drivers e de idiomas em Configurações): drivers editados à mão ficam;
  para pegar driver default novo nesta versão, apague o arquivo ou force
  a recriação. Drivers antigos que chamam `register.function_call`
  (namespace removido) quebram até a recriação — `function_call`/
  `function_export` agora são builtins diretos. O mesmo vale para os JSONs de idioma em `languages/`.
  Raízes antigas com drivers no topo (`sources/` etc.) são ignoradas —
  os defaults são semeados em `drivers/`.
- Lançamento pré-1.6 (`rd`/alpha/beta/1.2–1.5): o `mojang.f` monta o
  plano (args normalizados, Java 8), mas o cliente antigo espera os
  assets em layout de recursos (`--assetsDir`), não na loja hasheada —
  falta ao host instalar a cópia virtual/de recursos dessas eras.
- Downloads não têm retomada parcial (`.part`/Range): o corpo inteiro é
  baixado e escrito no destino.
- Portabilidade pressupõe: escrita na pasta do exe, `curl` no PATH,
  internet nos primeiros downloads. Caches de driver de GPU/SO e
  preferências do processo do jogo (JVM) ficam fora do controle do app.
- Backlog da auditoria do hotfix (não bloqueante): escrita de
  `accounts.json`/`settings.json`/índice de conteúdo não é atômica; excluir
  instância/usuário pode matar um jogo de outro alvo; as últimas linhas do
  console podem se perder ao sair; layout mínimo da GUI não tem scroll;
  `java_args` é dividido por espaço (sem suportar argumento com espaço);
  nomes reservados do Windows não são recusados; cobertura de glifos do
  `safe_text` e concorrência multi-instância seguem em aberto. Detalhes na
  sessão de auditoria em `docs/SESSIONS/`.

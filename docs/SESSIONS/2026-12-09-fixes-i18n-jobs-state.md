# Correções: i18n do núcleo, conteúdo, jobs da GUI e estado

## Objetivo

Corrigir os pontos frágeis mapeados na leitura completa do projeto:
erros do núcleo em pt-BR hardcoded, traversal/proveniência em conteúdo,
`ReqwestClient::download` sem checar status, drenos `mpsc` que travavam
para sempre se a thread morresse, resultados obsoletos entre jobs e
inconsistências de estado na GUI. Logging (>10 MiB apaga tudo) é
comportamento intencional e **não** mudou.

## O que foi feito

- **HTTP (reqwest):** `download` agora verifica status 2xx (espelho do
  `CurlClient`), aceita `body` e usa timeout de 300 s para downloads.
- **i18n do núcleo:** 39 novas chaves `core.error.*` (EN + pt-BR, 225 →
  265 chaves com `msg.job_lost`); helpers `languages::err(paths, …)` (com
  `Paths`, idioma de `settings.json`) e `err_default(…)` (helpers puros,
  JSON embutido EN). Todos os `FogueiraError::msg(format!("pt-BR…"))`
  viraram textos tipados. `Display` das variantes estruturais
  (`HomeNotFound`/`Io`/`Json`) passou ao idioma padrão (inglês).
- **Conteúdo:** `plain_filename`/`safe_join` rejeitam `..`, raiz e
  prefixo em nome de arquivo, caminhos de `.mrpack` e overrides — nada
  escapa do game dir. `install_content_file` grava proveniência no
  índice quando recebe a entrada (parâmetro novo); `install_modpack`
  grava a fonte de cada arquivo baixado. Na GUI, os `record_install`
  manuais (com resultado ignorado) saíram; o delete do arquivo antigo
  no update agora propaga erro.
- **Jobs da GUI:** cada canal carrega token de geração monotônico
  (`job_gen`); drenos ignoram geração velha. Sondagem virou
  `poll()` (`Ready`/`Pending`/`Dead`): remetente morto sem `Done`
  limpa o `rx` e loga `msg.job_lost`, destravando a guarda
  `rx.is_some()`. Busca/versões de loader/projeto/scan descartam o
  canal em voo ao redisparar; o scan confere a instância capturada.
- **Estado da GUI:** `reload_instances` preserva a seleção pelo id;
  `save_instance_config` edita pelo id de `editing` (não pela seleção);
  slider de memória virou draft (`memory_draft_mb`, persiste só no
  "Salvar", com revert em erro); `PickLanguage` reverte o id em memória
  se o save falhar; `driver_infos` é recarregado ao entrar no Explorar
  e ao abrir o seletor de loader.

## Decisões

- Erros estruturais sem `Paths` (validação de conta, campos obrigatórios
  de driver, launch) resolvem pelo JSON embutido em inglês — mesmo texto
  semeado no boot, idioma padrão. Não há cache global de idioma novo.
- Proveniência de arquivo de modpack guarda só a fonte (sem
  projeto/versão): o `.mrpack` não traz projeto por arquivo, e fingir
  um quebraria o "Atualizar" individual.
- **Sobre:** subtítulo da barra superior removido (`app.tagline` fora da
  UI, do enum `Text` e dos JSONs); página Sobre nova com a versão do app
  e a lista de licenças do grafo completo de dependências
  (`LICENSES.md` na raiz, gerada do `cargo metadata` e citada
  no README; o Sobre a inclui via `include_str!`).
  Filtrada depois para só pacotes cuja licença exige aviso/atribuição
  (saiu 1 de 484: `hexf-parse` CC0-1.0; o resto é MIT/Apache dual e
  afins, que exigem notice em qualquer caminho).
- **README.md** (raiz, em inglês): launcher offline não afiliado à
  Microsoft/Mojang, projeto não oficial sob MIT, lista de dependências
  com notice obrigatório (a mesma do Sobre) e o aviso de que o código
  foi gerado por IA sem revisão do autor (só arquitetura/decisões).
- Driver CurseForge removido do projeto a pedido (exigia API key);
  a fonte embarcada é só o Modrinth. Instalações existentes mantêm uma
  cópia já semeada em disco (o boot nunca apaga arquivo do usuário) —
  ela só some apagando à mão ou trocando a raiz.
- Docs Fogo: removidas afirmações de comportamento por driver (ex.:
  estratégia Fabric/Quilt/Forge nos contratos); ficam launcher,
  linguagem e as APIs por capacidade que o launcher define. Divergências
  restantes (`elif`, `;`, precedência, limites, "Pratt") corrigidas.
- Skins/capas apagadas do `PLAN.md` (§1, §3.2, §5.3, §5.9, antiga Fase 7
  e risco correspondente); a fase de polimento virou Fase 7. O
  `AGENTS.md` acompanhou a renumeração. Sessões antigas mantidas como
  histórico.

## Verificação

- `cargo test --workspace`: 40 testes (37 + `err_default`, + traversal de
  conteúdo e de modpack; proveniência asserida nos testes existentes).
- `cargo check -p fogueira-core --features reqwest`, clippy e fmt
  verdes (ver saída da sessão).

## Próximos passos

- Validação ao vivo de Forge/NeoForge (processors) e do Explorar.
- Atualizar instância importada de modpack quando o pack mudar.
- Polimentos da Fase 7 (PLAN §8).

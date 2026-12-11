# GUI / UX (inspirada no SKLauncher)

- **Barra lateral:** Início, Instâncias, Conta, Configurações, Explorar,
  Conteúdo, Console, Sobre.
- **Início:** conta ativa (sem UUID), instância selecionada
  (Java efetivo), botões **Jogar** e **Parar**. Rodapé fixo de 1 linha
  (mensagens longas truncam).
- **Instâncias:** criar (nome, versão via seletor com busca, loader via
  seletor de drivers), selecionar, editar
  (nome/versão/loader/Java/argumentos Java) e excluir — exclusão
  sempre com confirmação (conta, instância e conteúdo idem).
- **Conta:** lista mínima (**Editar**/**Excluir** por usuário — ativar fica
  dentro do Editar). A subpágina Editar mostra o nome, o tipo de geração do
  UUID ("gerado pelo padrão v4/v3" ou personalizado) e o UUID **censurado**
  (`••••…`) atrás do toggle Mostrar/Ocultar (censura de novo ao sair da
  subpágina ou da página); botões **Regenerar v3**/**Regenerar v4** e campo
  de UUID personalizado.
- **Explorar:** fonte e tipos vindos do registro (`meta()`), busca filtrada
  por MC+loader da instância **paginada** (`1/5`, anterior/próxima; zera em
  nova busca, ao sair da página ou ao trocar fonte/categoria); versões do
  projeto → instalar em background (modpack cria instância nova). Com loader
  sem mods (meta `mods = false`, ex.: vanilla) fica sob o mesmo overlay
  escuro do Conteúdo.
- **Conteúdo instalado:** escanear → checagem automática de atualizações
  (botão **Atualizar só aparece se houver versão nova** mais nova que a
  instalada, pela declaração da fonte), ativar/desativar, excluir com
  confirmação. Com loader sem mods, overlay escuro no lugar da página.
- **Configurações (do usuário ativo):** idioma (seletor — aplica e persiste
  na hora, no arquivo do usuário), provedor de Java, **Forçar
  recriação dos drivers padrão** (sobrescreve os `.f` shipped em
  `drivers/`; extras do usuário intactos) e **Forçar reescrita das
  linguagens padrão** (reescreve os JSONs shipped em `languages/`; extras
  intactos, dicionário recarregado na hora). Sem campo de memória: heap/flags
  são literais do driver de runtime, ajustáveis por instância em
  `java_args`.
- **Console:** saída do jogo + ações, caminho do log, limpar/abrir pasta.
- **Sobre:** versão do app e licenças de terceiros (dependências com
  notice obrigatório do `cargo metadata`, em `LICENSES.md`).
- **i18n:** textos via variantes de `languages::Text` convertidas dos
  `languages/*.json` em disco (idiomas shipped em paridade de chaves,
  cobertos por teste — contagem atual no
  [`docs/status/o-que-funciona.md`](../status/o-que-funciona.md); descoberta pelo `meta` de
  cada JSON — soltar um JSON novo basta, sem recompilar). A regra
  (núcleo não conhece idioma pelo nome; exceção do embutido) mora em
   [`RULES.md`](../../RULES.md) §"Idiomas humanos são dados"; suporte e
   cuidados detalhados em
   [`docs/linguagens/`](../linguagens/linguagens_suportadas.md) — aqui só o
   ponteiro, sem repetir a exceção. O idioma ativo é um id no `settings.json` **do usuário** e o
  seletor (busca + lista, estilo Minecraft) aplica na hora.

Estado de UI: struct raiz `App` (`crates/gui/src/app/mod.rs`) guarda `Paths`,
`Settings`, contas/instâncias carregadas, seleções, canais dos jobs em
andamento e as traduções do idioma ativo.

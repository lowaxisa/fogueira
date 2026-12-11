# O que já funciona (tudo via drivers `.f`, núcleo genérico)

vanilla offline completo (manifesto→plano→install idempotente→launch com
streaming); JVM gerenciada pelo `majorVersion` do manifesto (download
SHA-256; flags do driver de runtime + `java_args` por instância — contrato em
[`docs/FOGO/contratos/runtime.md`](../FOGO/contratos/runtime.md));
loaders Fabric/Quilt/Forge/NeoForge como planos (merge de version JSON,
libraries/files/processors executados pelo núcleo); Explora Modrinth com
paginação e instala mod/textura/shader/modpack (`.mrpack` com
files+overrides); gestão de conteúdo com proveniência
(ativar/desativar/excluir/atualizar — botão só quando há versão nova,
checada ao montar a lista); contas offline com UUID de jogador aleatório
por conta (regenerar/personalizar na página Conta); i18n tipado por
usuário em 9 idiomas (**417 chaves por idioma** em paridade; lista e cuidados em
[`docs/linguagens/`](../linguagens/linguagens_suportadas.md)); exe único
portátil (respeitando `FOGUEIRA_HOME`/`FOGUEIRA_NO_PORTABLE` no bootstrap
e na resolução de raiz); guardas de profundidade do Fogo (parser/AST/JSON com tetos e
erro tipado localizado — tetos em
[`docs/FOGO/implementacao.md`](../FOGO/implementacao.md)); código modularizado
por responsabilidade única, teto de 600 linhas por arquivo de produção
(`RULES.md`) — nenhum `.rs` de produção acima do teto. Namespaces
resolvidos por união de capacidades do `meta()` (`network`/`root`/
`runtime`); registro entre módulos como builtins diretos
`function_call`/`function_export`, sem capacidade `register`.

# Capacidade `module` (lib fora do domínio)

`module` **não libera namespace nenhum** — é um marcador:
quem tem `module` é lib/módulo avulso, fora da seleção de
domínio do Rust (fontes, loaders, runtimes, infos da UI),
embora siga acessível pelo registro via builtin `function_call`.
Tudo que mora em `misc/` ganha `module` **automaticamente no
loader** (sem declarar, sem duplicar se já declarado) — é a
única exceção por pasta do carregamento, feita pra o resto do
código filtrar só por capacidade (`iter_where(|d|
!d.has_capability("module"))`, espelhado em
`Driver::is_domain_driver()`), nunca pela pasta. Declarar
`module` num driver de `find/`/`load/` tem o mesmo efeito.

# Árvore da GUI

```
main.rs                  # bootstrap iced, ícone procedural, exe único/portátil
app/
  mod.rs                 # App, Page, Default, estado (helpers de domínio)
  message.rs             # Message, eventos de job (Install/Content/Poll)
  text.rs                # tr/say/log traduzidos da casca
  subscription.rs        # relógio da GUI (tick em camadas + F11)
  manage.rs              # contas (criar/ativar/excluir) + instância (salvar/excluir)
  play.rs                # pipeline Jogar em thread + dreno do console
  fetch.rs               # jobs de listas/busca (versões do jogo/loader, search c/ paginação, versões do projeto)
  content_jobs.rs        # jobs de conteúdo (instalar .mrpack/arquivo, atualizar)
  content_scan.rs        # scan do conteúdo instalado (job em thread)
  update.rs              # update() — roteamento de mensagens
  view.rs                # view() — header, navegação lateral, rodapé
ui/
  home.rs                # conta/instância ativa, Jogar / Parar
  instances.rs           # criar/listar/editar instância (+ seletores)
  account.rs             # contas offline (UUID: toggle, regenerar, personalizar)
  settings.rs            # idioma (seletor), provedor Java, recriar drivers/idiomas padrão
  explore.rs             # fontes/tipos do registro, busca, versões, instalar
  content.rs             # conteúdo instalado: ativar/desativar, atualizar, excluir
  console.rs             # console + arquivo de log (limpar / abrir pasta)
  confirm.rs             # confirmação de exclusão (conta, instância, conteúdo)
  version_picker.rs      # escolher versão do jogo (busca ao digitar)
  loader_picker.rs       # escolher versão do loader (drivers do registro)
  language_picker.rs     # escolher idioma (aplicação imediata ao clicar)
  about.rs               # versão do app + licenças de terceiros (LICENSES.md)
  mod.rs                 # declarações dos módulos de UI + helpers (section)
```

Jobs, canais e cadência do tick: ver [`concorrencia.md`](concorrencia.md).

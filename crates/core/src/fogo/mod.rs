//! Sub-linguagem **Fogo** (`.f`): lexer, parser e interpretador tree-walking.
//!
//! Cada driver (`*.f`) é um módulo Fogo que expõe funções de um contrato
//! fixo por capacidade (`meta`, `search`, `loader_plan`, ...). O Rust apenas
//! carrega o módulo, injeta o transporte HTTP e chama as funções — nunca
//! conhece endpoints específicos.

pub mod ast;
pub mod error;
pub mod fs_api;
pub mod interp;
mod lexer;
mod parser;
pub mod stdlib;
pub mod super_api;
pub mod value;

use std::path::PathBuf;
use std::rc::Rc;

use crate::http::HttpClient;
use ast::Stmt;
use error::FogoError;
use interp::{Env, Interpreter, new_env};
use value::Value;

/// Módulo Fogo já inicializado: globais + interpretador reutilizável.
/// Tudo compartilhável via `&self` (interpretador com `Cell`, escopos
/// com `Rc<RefCell>`): chamadas aninhadas entre módulos — inclusive do
/// módulo para si mesmo, via `register.function_call` — não borram nada.
pub struct FogoModule {
    globals: Env,
    interp: Interpreter,
    api_state: Rc<stdlib::ModuleApiState>,
    calls: Rc<stdlib::CallRegistry>,
}

impl FogoModule {
    /// Estado da API `register` deste módulo (exports + chamador).
    pub fn api_state(&self) -> &Rc<stdlib::ModuleApiState> {
        &self.api_state
    }

    /// Registro compartilhado de chamadas (`register.function_call`).
    pub fn call_registry(&self) -> &Rc<stdlib::CallRegistry> {
        &self.calls
    }

    /// Compila e executa o código de inicialização, expondo a biblioteca padrão
    /// com o transporte HTTP informado.
    pub fn from_source(source: &str, http: Rc<dyn HttpClient>) -> Result<Self, FogoError> {
        Self::from_source_with_fs(
            source,
            http,
            None,
            Rc::new(stdlib::CallRegistry::default()),
            "",
        )
    }

    /// Como [`Self::from_source`], expondo também o namespace `fs`
    /// (arquivos relativos a `fs_root`) — só para drivers `root`.
    /// `calls` é o registro compartilhado do `DriverRegistry` dono;
    /// `caller_path` é o caminho do arquivo `.f` deste módulo.
    pub fn from_source_with_fs(
        source: &str,
        _http: Rc<dyn HttpClient>,
        fs_root: Option<PathBuf>,
        calls: Rc<stdlib::CallRegistry>,
        caller_path: impl Into<String>,
    ) -> Result<Self, FogoError> {
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        let tokens = lexer::tokenize(source)?;
        let stmts = parser::parse(tokens)?;
        let globals = new_env(None);
        let api_state = Rc::new(stdlib::ModuleApiState::new(caller_path));
        stdlib::install(&globals, fs_root, api_state.clone());
        let interp = Interpreter::new();
        interp.run_module(&stmts, &globals)?;
        Ok(Self {
            globals,
            interp,
            api_state,
            calls,
        })
    }

    /// Instala os namespaces da capacidade `network` (`http` +
    /// `archive`) — pós-meta, só p/ quem a declara.
    pub fn install_network(&self, http: Rc<dyn HttpClient>) {
        stdlib::install_network(&self.globals, http);
    }

    /// Instala `register.function_call` — pós-meta, só p/ quem
    /// declara a capacidade `register` (o namespace `register` já
    /// existe desde o load só com `function_export`, p/ a declaração
    /// no topo do `.f`).
    pub fn install_register_call(&self) {
        stdlib::install_register_call(&self.globals, self.calls.clone(), self.api_state.clone());
    }

    /// Instala a super API (fs + process + http.download) — só para
    /// drivers `root` aceitos, após o `meta()` declarar a capacidade.
    /// Inclui o `path.exists` absoluto (sonda read-only).
    pub fn install_super_api(
        &self,
        http: Rc<dyn HttpClient>,
        root: PathBuf,
        processes: Rc<super_api::ProcessRegistry>,
    ) {
        fs_api::install_fs(&self.globals, root.clone(), false);
        stdlib::install_path_exists(&self.globals);
        super_api::install_process(&self.globals, processes, root.clone());
        super_api::install_http_download(&self.globals, http, root);
    }

    /// Visão read-only da pasta das JVMs (`fs` sem escrita) — drivers
    /// com capacidade `runtime`: veem a fundo, não mexem, não executam.
    /// Inclui o `path.exists` absoluto (sonda read-only dos candidatos
    /// de Java do sistema, ex.: o runner genérico).
    pub fn install_java_view(&self, java_root: PathBuf) {
        fs_api::install_fs(&self.globals, java_root, true);
        stdlib::install_path_exists(&self.globals);
    }

    /// Escopo global do módulo.
    pub fn globals(&self) -> &Env {
        &self.globals
    }

    /// Indica se uma função de topo existe.
    pub fn has_function(&self, name: &str) -> bool {
        matches!(
            interp::env_get(&self.globals, name),
            Some(Value::Function(_))
        )
    }

    /// Chama uma função de topo com os argumentos dados (chamada externa:
    /// reinicia os limites de passos/profundidade).
    pub fn call(&self, name: &str, args: Vec<Value>) -> Result<Value, FogoError> {
        let function = interp::env_get(&self.globals, name)
            .ok_or_else(|| FogoError::runtime(format!("função '{name}' não definida"), 0, 0))?;
        self.interp.begin_call();
        self.interp.call_value(&function, args, 0, 0)
    }

    /// Como [`Self::call`] **sem** reiniciar os limites — para chamadas
    /// aninhadas via `register.function_call` (outro módulo ou este mesmo),
    /// mantendo passos/profundidade acumulados da chamada externa.
    pub fn call_nested(&self, name: &str, args: Vec<Value>) -> Result<Value, FogoError> {
        let function = interp::env_get(&self.globals, name)
            .ok_or_else(|| FogoError::runtime(format!("função '{name}' não definida"), 0, 0))?;
        self.interp.call_value(&function, args, 0, 0)
    }

    /// Executa um script de teste/uso (comandos soltos) no escopo global.
    pub fn run_script(&self, stmts: &[Stmt]) -> Result<Value, FogoError> {
        self.interp.begin_call();
        self.interp.run_script(&self.globals, stmts)
    }
}

pub use value::Value as FogoValue;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{HttpClient, HttpRequest, HttpResponse};

    struct NullHttp;

    impl HttpClient for NullHttp {
        fn request(&self, _req: HttpRequest) -> Result<HttpResponse, String> {
            Err("sem rede no teste".to_string())
        }

        fn download(&self, _req: HttpRequest) -> Result<Vec<u8>, String> {
            Err("sem rede no teste".to_string())
        }
    }

    fn module(source: &str) -> FogoModule {
        FogoModule::from_source(source, Rc::new(NullHttp)).expect("compila módulo")
    }

    #[test]
    fn aritmetica_e_chamadas() {
        let module = module(
            "function soma(a, b)\n  return a + b\nend\nfunction dobro(x)\n  return soma(x, x)\nend\n",
        );
        let value = module
            .call("dobro", vec![Value::Number(21.0)])
            .expect("chama dobro");
        match value {
            Value::Number(n) => assert_eq!(n, 42.0),
            other => panic!("esperava number, veio {other:?}"),
        }
    }

    #[test]
    fn if_elif_else() {
        let module = module(
            "function sinal(x)\n  if x < 0 then\n    return \"neg\"\n  elseif x == 0 then\n    return \"zero\"\n  else\n    return \"pos\"\n  end\nend\n",
        );
        for (input, expected) in [(-1.0, "neg"), (0.0, "zero"), (7.0, "pos")] {
            let value = module
                .call("sinal", vec![Value::Number(input)])
                .expect("chama sinal");
            match value {
                Value::Str(text) => assert_eq!(text.as_ref(), expected, "sinal({input})"),
                other => panic!(
                    "sinal({input}): esperado string, veio {}",
                    other.type_name()
                ),
            }
        }
    }

    #[test]
    fn for_em_lista_e_mapa() {
        let module = module(
            "function total(items)\n  sum = 0\n  for _, n in items do\n    sum = sum + n\n  end\n  return sum\nend\nfunction pares(m)\n  out = []\n  for k, v in m do\n    push(out, k .. \"=\" .. tostring(v))\n  end\n  return out\nend\n",
        );
        let list = Value::list(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0),
        ]);
        match module.call("total", vec![list]).unwrap() {
            Value::Number(n) => assert_eq!(n, 6.0),
            other => panic!("esperava number, veio {other:?}"),
        }

        let mut entries = std::collections::HashMap::new();
        entries.insert("a".to_string(), Value::Number(1.0));
        let value = module.call("pares", vec![Value::map(entries)]).unwrap();
        match value {
            Value::List(items) => assert_eq!(items.borrow().len(), 1),
            other => panic!("esperava list, veio {other:?}"),
        }
    }

    #[test]
    fn concat_e_veracidade() {
        let module = module(
            "function rotulo(x)\n  return (x and \"sim\") or \"nao\"\nend\nfunction nome(n)\n  return \"mod-\" .. n\nend\n",
        );
        match module.call("rotulo", vec![Value::Bool(true)]).unwrap() {
            Value::Str(s) => assert_eq!(&*s, "sim"),
            other => panic!("esperava string, veio {other:?}"),
        }
        match module.call("rotulo", vec![Value::Nil]).unwrap() {
            Value::Str(s) => assert_eq!(&*s, "nao"),
            other => panic!("esperava string, veio {other:?}"),
        }
        match module.call("nome", vec![Value::Number(3.0)]).unwrap() {
            Value::Str(s) => assert_eq!(&*s, "mod-3"),
            other => panic!("esperava string, veio {other:?}"),
        }
    }

    #[test]
    fn try_except_captura_e_propaga() {
        let module = module(
            "function seguro(x)\n  try\n    if x < 0 then error(\"negativo\") end\n    return \"ok:\" .. tostring(x)\n  except err\n    return \"capturou:\" .. err\n  end\nend\nfunction sem_erro_nomeado()\n  try\n    y = 10 / 0\n    return \"nunca\"\n  except\n    return \"dividiu\"\n  end\nend\nfunction retorno_dentro()\n  try\n    return \"dentro\"\n  except\n    return \"fora\"\n  end\nend\nfunction erro_no_tratador()\n  try\n    error(\"primeiro\")\n  except e\n    error(\"segundo:\" .. e)\n  end\nend\nfunction aninhado()\n  try\n    try\n      error(\"interno\")\n    except e1\n      error(\"externo\")\n    end\n  except e2\n    return \"pegou:\" .. e2\n  end\nend\nfunction tratou()\n  return \"tratou\"\nend\nfunction except_sem_nome()\n  try\n    error(\"x\")\n  except\n    tratou()\n    return tratou()\n  end\nend\n",
        );
        let ok = module.call("seguro", vec![Value::Number(3.0)]).unwrap();
        match ok {
            Value::Str(s) => assert_eq!(&*s, "ok:3"),
            other => panic!("esperava string, veio {other:?}"),
        }
        // erro real cai no except, com a mensagem do erro na variável
        let caught = module.call("seguro", vec![Value::Number(-1.0)]).unwrap();
        match caught {
            Value::Str(s) => {
                assert!(s.starts_with("capturou:"), "{s}");
                assert!(s.contains("negativo"), "{s}");
            }
            other => panic!("esperava string, veio {other:?}"),
        }
        match module.call("sem_erro_nomeado", vec![]).unwrap() {
            Value::Str(s) => assert_eq!(&*s, "dividiu"),
            other => panic!("esperava string, veio {other:?}"),
        }
        match module.call("retorno_dentro", vec![]).unwrap() {
            Value::Str(s) => assert_eq!(&*s, "dentro"),
            other => panic!("esperava string, veio {other:?}"),
        }
        // erro dentro do tratador propaga (não é recapturado)
        match module.call("erro_no_tratador", vec![]) {
            Err(e) => assert!(e.message.contains("segundo:"), "{e}"),
            other => panic!("esperava erro propagado, veio {other:?}"),
        }
        // try aninhado: erro do tratador interno cai no externo
        match module.call("aninhado", vec![]).unwrap() {
            Value::Str(s) => assert!(s.contains("externo"), "{s}"),
            other => panic!("esperava string, veio {other:?}"),
        }
        // `except` sem nome NÃO consome o Ident da linha seguinte.
        match module.call("except_sem_nome", vec![]).unwrap() {
            Value::Str(s) => assert_eq!(&*s, "tratou"),
            other => panic!("esperava string, veio {other:?}"),
        }
    }
}

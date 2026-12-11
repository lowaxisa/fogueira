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

use ast::Stmt;
use error::FogoError;
use fogueira_base::http::HttpClient;
use fogueira_base::languages::{Text, tr_default};
use interp::{Env, Interpreter, new_env};
use value::Value;

/// Módulo Fogo já inicializado: globais + interpretador reutilizável.
/// Tudo compartilhável via `&self` (interpretador com `Cell`, escopos
/// com `Rc<RefCell>`): chamadas aninhadas entre módulos — inclusive do
/// módulo para si mesmo, via `function_call` — não borram nada.
pub struct FogoModule {
    globals: Env,
    interp: Interpreter,
    api_state: Rc<stdlib::ModuleApiState>,
    calls: Rc<stdlib::CallRegistry>,
}

/// Namespaces de um módulo, resolvidos **antes** do topo rodar a
/// partir das capacidades sondadas do `meta()` — tabela única em
/// [`ModuleGates::from_capabilities`]: cada capacidade libera seus
/// namespaces e várias capacidades somam (união). Sem a capacidade,
/// o namespace nem é instalado. Os builtins diretos do registro
/// (`function_export`/`function_call`) são de todos, sem gate.
#[derive(Debug, Clone, Default)]
pub struct ModuleGates {
    /// Capacidade `network`: instala `http` + `archive` (sem
    /// `http.download`, que escreve arquivo e continua do root).
    pub network: bool,
    /// Raiz do escopo do `fs` (e de `path.exists`): a raiz de dados
    /// p/ root aceito (gravável) ou `java/` p/ `runtime` (read-only).
    /// Um escopo só — em combo, o do root vence (ver o resolver).
    pub fs_root: Option<PathBuf>,
    /// `fs` read-only (visão das JVMs do `runtime`); `false` é a
    /// super API gravável do root aceito.
    pub fs_read_only: bool,
    /// Super API do root aceito: `process` + `http.download`
    /// escopados à raiz de dados (`fs_root` gravável).
    pub super_api: bool,
}

impl ModuleGates {
    /// Tabela capacidade → namespaces, a partir do `meta()` sondado
    /// (dados do registro): `network` libera `http`/`archive`;
    /// `root` aceito (pasta `root/` + capacidade `root`) libera a
    /// super API inteira; `runtime` sem `module` libera a visão
    /// read-only de `java/` + `path`. Capacidades somam por união —
    /// a única precedência é a do `fs`: no combo `root`+`runtime`
    /// vale o escopo gravável da raiz de dados (o read-only de
    /// `java/` fica subsumido), nunca o último a instalar.
    pub fn from_capabilities(
        capabilities: &[String],
        in_root_dir: bool,
        data_root: Option<PathBuf>,
    ) -> Self {
        let has = |capability: &str| capabilities.iter().any(|cap| cap == capability);
        let root_accepted = in_root_dir && has("root");
        let (fs_root, fs_read_only) = if root_accepted {
            (data_root.clone(), false)
        } else if has("runtime") && !has("module") {
            (data_root.map(|root| root.join("java")), true)
        } else {
            (None, false)
        };
        Self {
            network: has("network"),
            fs_root,
            fs_read_only,
            super_api: root_accepted,
        }
    }
}

impl FogoModule {
    /// Estado da API do registro deste módulo (exports + chamador).
    pub fn api_state(&self) -> &Rc<stdlib::ModuleApiState> {
        &self.api_state
    }

    /// Registro compartilhado de chamadas (`function_call`).
    pub fn call_registry(&self) -> &Rc<stdlib::CallRegistry> {
        &self.calls
    }

    /// Compila e executa o código de inicialização só com os builtins
    /// puros (sem namespace de capacidade nenhum) — uso direto/testes.
    pub fn from_source(source: &str, http: Rc<dyn HttpClient>) -> Result<Self, FogoError> {
        Self::from_source_gated(
            source,
            http,
            Rc::new(stdlib::CallRegistry::default()),
            "",
            Rc::new(super_api::ProcessRegistry::default()),
            ModuleGates::default(),
        )
    }

    /// Tokeniza + analisa `source` uma única vez, produzindo o programa
    /// (AST) que [`Self::probe_meta_from_program`] e
    /// [`Self::from_program_gated`] consomem — sonda e carga compartilham
    /// o mesmo parse em vez de tokenizar duas vezes.
    pub fn parse_source(source: &str) -> Result<Vec<Stmt>, FogoError> {
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        let tokens = lexer::tokenize(source)?;
        parser::parse(tokens)
    }

    /// Como [`Self::from_source`], mas com os namespaces liberados
    /// pelos `gates` instalados **antes** de executar o topo (presença
    /// estrita: sem a capacidade sondada, o namespace nem existe).
    /// `calls` é o registro compartilhado do `DriverRegistry` dono;
    /// `caller_path` é o caminho do arquivo `.f` deste módulo.
    pub fn from_source_gated(
        source: &str,
        http: Rc<dyn HttpClient>,
        calls: Rc<stdlib::CallRegistry>,
        caller_path: impl Into<String>,
        processes: Rc<super_api::ProcessRegistry>,
        gates: ModuleGates,
    ) -> Result<Self, FogoError> {
        let stmts = Self::parse_source(source)?;
        Self::from_program_gated(stmts, http, calls, caller_path, processes, gates)
    }

    /// Como [`Self::from_source_gated`], mas a partir de um programa já
    /// analisado por [`Self::parse_source`] — a carga gated não
    /// re-tokeniza o que a sonda do `meta()` já analisou.
    pub fn from_program_gated(
        stmts: Vec<Stmt>,
        http: Rc<dyn HttpClient>,
        calls: Rc<stdlib::CallRegistry>,
        caller_path: impl Into<String>,
        processes: Rc<super_api::ProcessRegistry>,
        gates: ModuleGates,
    ) -> Result<Self, FogoError> {
        let globals = new_env(None);
        let api_state = Rc::new(stdlib::ModuleApiState::new(caller_path));
        stdlib::install_pure(&globals);
        stdlib::install_register_builtins(&globals, calls.clone(), api_state.clone());
        if gates.network {
            stdlib::install_network(&globals, http.clone());
        }
        if let Some(root) = &gates.fs_root {
            fs_api::install_fs(&globals, root.clone(), gates.fs_read_only);
            stdlib::install_path_exists(&globals);
            if gates.super_api {
                super_api::install_process(&globals, processes.clone(), root.clone());
                super_api::install_http_download(&globals, http.clone(), root.clone());
            }
        }
        let interp = Interpreter::new();
        interp.run_module(&stmts, &globals)?;
        Ok(Self {
            globals,
            interp,
            api_state,
            calls,
        })
    }

    /// Sonda o `meta()` **sem executar o resto do módulo**: compila,
    /// declara só a função `meta` num ambiente com os builtins puros
    /// e a chama. É daqui que saem as capacidades que ligam cada
    /// namespace, antes do topo rodar.
    pub fn probe_meta(source: &str) -> Result<Value, FogoError> {
        let stmts = Self::parse_source(source)?;
        Self::probe_meta_from_program(&stmts)
    }

    /// Como [`Self::probe_meta`], mas a partir de um programa já
    /// analisado por [`Self::parse_source`] — mesma sonda, sem o
    /// segundo tokenize+parse.
    pub fn probe_meta_from_program(stmts: &[Stmt]) -> Result<Value, FogoError> {
        let meta_stmts: Vec<Stmt> = stmts
            .iter()
            .filter(|stmt| matches!(stmt, Stmt::FunctionDecl { name, .. } if name == "meta"))
            .cloned()
            .collect();
        let globals = new_env(None);
        stdlib::install_pure(&globals);
        stdlib::install_register_builtins(
            &globals,
            Rc::new(stdlib::CallRegistry::default()),
            Rc::new(stdlib::ModuleApiState::new("")),
        );
        let interp = Interpreter::new();
        interp.run_module(&meta_stmts, &globals)?;
        let function = interp::env_get(&globals, "meta").ok_or_else(|| {
            FogoError::runtime(
                tr_default(
                    Text::CoreErrorFogoFunctionNotDefined,
                    &[("name", "meta".to_string())],
                ),
                0,
                0,
            )
        })?;
        interp.call_value(&function, Vec::new(), 0, 0)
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
        let function = interp::env_get(&self.globals, name).ok_or_else(|| {
            FogoError::runtime(
                tr_default(
                    Text::CoreErrorFogoFunctionNotDefined,
                    &[("name", name.to_string())],
                ),
                0,
                0,
            )
        })?;
        self.interp.begin_call();
        self.interp.call_value(&function, args, 0, 0)
    }

    /// Como [`Self::call`] **sem** reiniciar os limites — para chamadas
    /// aninhadas via `function_call` (outro módulo ou este mesmo),
    /// mantendo passos/profundidade acumulados da chamada externa.
    pub fn call_nested(&self, name: &str, args: Vec<Value>) -> Result<Value, FogoError> {
        let function = interp::env_get(&self.globals, name).ok_or_else(|| {
            FogoError::runtime(
                tr_default(
                    Text::CoreErrorFogoFunctionNotDefined,
                    &[("name", name.to_string())],
                ),
                0,
                0,
            )
        })?;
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
    use fogueira_base::http::{HttpClient, HttpRequest, HttpResponse};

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
    fn arithmetic_and_calls() {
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
    fn for_over_list_and_map() {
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
    fn concat_and_truthiness() {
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
    fn try_except_catches_and_propagates() {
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

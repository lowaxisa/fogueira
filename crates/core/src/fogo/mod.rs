//! Sub-linguagem **Fogo** (`.f`): lexer, parser e interpretador tree-walking.
//!
//! Cada driver (`*.f`) é um módulo Fogo que expõe funções de um contrato
//! fixo por capacidade (`meta`, `search`, `loader_plan`, ...). O Rust apenas
//! carrega o módulo, injeta o transporte HTTP e chama as funções — nunca
//! conhece endpoints específicos.

pub mod ast;
pub mod error;
pub mod interp;
mod lexer;
mod parser;
pub mod stdlib;
pub mod value;

use std::rc::Rc;

use crate::http::HttpClient;
use ast::Stmt;
use error::FogoError;
use interp::{Env, Interpreter, new_env};
use value::Value;

/// Módulo Fogo já inicializado: globais + interpretador reutilizável.
pub struct FogoModule {
    globals: Env,
    interp: Interpreter,
}

impl FogoModule {
    /// Compila e executa o código de inicialização, expondo a biblioteca padrão
    /// com o transporte HTTP informado.
    pub fn from_source(source: &str, http: Rc<dyn HttpClient>) -> Result<Self, FogoError> {
        let source = source.strip_prefix('\u{feff}').unwrap_or(source);
        let tokens = lexer::tokenize(source)?;
        let stmts = parser::parse(tokens)?;
        let globals = new_env(None);
        stdlib::install(&globals, http);
        let mut interp = Interpreter::new();
        interp.run_module(&stmts, &globals)?;
        Ok(Self { globals, interp })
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

    /// Chama uma função de topo com os argumentos dados.
    pub fn call(&mut self, name: &str, args: Vec<Value>) -> Result<Value, FogoError> {
        let function = interp::env_get(&self.globals, name)
            .ok_or_else(|| FogoError::runtime(format!("função '{name}' não definida"), 0, 0))?;
        self.interp.begin_call();
        self.interp.call_value(&function, args, 0, 0)
    }

    /// Executa um script de teste/uso (comandos soltos) no escopo global.
    pub fn run_script(&mut self, stmts: &[Stmt]) -> Result<Value, FogoError> {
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
        let mut module = module(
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
        let mut module = module(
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
        let mut module = module(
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
        let mut module = module(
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
}

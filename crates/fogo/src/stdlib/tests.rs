//! Testes da stdlib Fogo (limites de aninhamento/serialização).

use super::json::{MAX_JSON_DEPTH, to_json};
use super::*;

#[test]
fn deep_value_returns_error_not_overflow() {
    // Lista aninhada em runtime bem além do teto: Err, não stack overflow.
    let mut value = Value::list(vec![Value::Number(1.0)]);
    for _ in 0..(MAX_JSON_DEPTH + 100) {
        value = Value::list(vec![value]);
    }
    assert!(to_json(&value).is_err());
}

#[test]
fn cycle_via_push_in_script_errors_not_overflow() {
    // Ciclo criado em Fogo: a = []; push(a, a); json.encode(a)
    struct NullHttp;
    impl fogueira_base::http::HttpClient for NullHttp {
        fn request(
            &self,
            _req: fogueira_base::http::HttpRequest,
        ) -> Result<fogueira_base::http::HttpResponse, String> {
            Err("sem rede no teste".to_string())
        }
        fn download(&self, _req: fogueira_base::http::HttpRequest) -> Result<Vec<u8>, String> {
            Err("sem rede no teste".to_string())
        }
    }
    let module = crate::FogoModule::from_source(
        "function ciclo()\n  a = []\n  push(a, a)\n  return json.encode(a)\nend\n",
        Rc::new(NullHttp),
    )
    .expect("módulo compila");
    let result = module.call("ciclo", vec![]);
    assert!(result.is_err(), "ciclo deve dar Err, não abortar");
}

#[test]
fn moderate_nesting_still_serializes() {
    let mut value = Value::list(vec![Value::Number(1.0)]);
    for _ in 0..50 {
        value = Value::list(vec![value]);
    }
    assert!(to_json(&value).is_ok());
}

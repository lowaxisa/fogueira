//! Argumentos de launch do JSON de versão instalado (formato público do
//! manifesto), filtrados por rules para a plataforma atual. O plano do
//! loader herda desta versão base: o driver só declara os args próprios.

use serde_json::Value;

use super::game::platform;

#[derive(Debug, Default)]
pub struct BaseLaunchArgs {
    pub jvm: Vec<String>,
    pub game: Vec<String>,
}

/// Extrai do JSON cru da versão os args de JVM/jogo já normalizados para o
/// vocabulário de placeholders do host.
pub fn read_base_args(json: &Value, main_class: &str) -> BaseLaunchArgs {
    let (os, arch) = platform();
    let mut out = BaseLaunchArgs::default();
    if let Some(arguments) = json.get("arguments") {
        out.jvm = flatten(arguments.get("jvm"), &os, &arch);
        out.game = flatten(arguments.get("game"), &os, &arch);
    } else if let Some(legacy) = json.get("minecraftArguments").and_then(Value::as_str) {
        out.jvm
            .push("-Djava.library.path=${natives_directory}".to_string());
        out.game = legacy.split_whitespace().map(normalize).collect();
    }
    out.jvm = strip_classpath_and_main(out.jvm, main_class);
    out
}

fn normalize(token: &str) -> String {
    token
        .replace("${user_properties}", "{}")
        .replace("${auth_session}", "${auth_access_token}")
        .replace("${game_assets}", "${assets_root}")
}

fn flatten(list: Option<&Value>, os: &str, arch: &str) -> Vec<String> {
    let Some(Value::Array(items)) = list else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        match item {
            Value::String(text) => out.push(normalize(text)),
            Value::Object(map) => {
                if !rules_allow(map.get("rules"), os, arch) {
                    continue;
                }
                match map.get("value") {
                    Some(Value::String(text)) => out.push(normalize(text)),
                    Some(Value::Array(values)) => {
                        for value in values {
                            if let Value::String(text) = value {
                                out.push(normalize(text));
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

fn rules_allow(rules: Option<&Value>, os: &str, arch: &str) -> bool {
    let Some(Value::Array(rules)) = rules else {
        return true;
    };
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if !rule_matches(rule, os, arch) {
            continue;
        }
        allowed = rule.get("action").and_then(Value::as_str) == Some("allow");
    }
    allowed
}

fn rule_matches(rule: &Value, os: &str, arch: &str) -> bool {
    if let Some(want) = rule.get("os") {
        if let Some(name) = want.get("name").and_then(Value::as_str)
            && name != os
        {
            return false;
        }
        if let Some(want_arch) = want.get("arch").and_then(Value::as_str)
            && want_arch != arch
        {
            return false;
        }
    }
    if let Some(Value::Object(features)) = rule.get("features") {
        // O host não liga nenhuma feature opcional (demo, resolução
        // customizada, quick play): só casa regra que espera `false`.
        for (_, want) in features {
            if want.as_bool().unwrap_or(false) {
                return false;
            }
        }
    }
    true
}

#[allow(clippy::items_after_test_module)]
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn merges_rules_normalizes_and_strips_classpath_main() {
        let main = "net.minecraft.client.main.Main";
        let json = json!({
            "arguments": {
                "jvm": [
                    "-Xmx2G",
                    "-cp", "${classpath}", main,
                    "-Djava.library.path=${natives_directory}"
                ],
                "game": [
                    "--username", "${auth_player_name}",
                    {
                        "rules": [{"action": "allow", "features": {"has_custom_resolution": true}}],
                        "value": ["--width", "${resolution_width}"]
                    }
                ]
            }
        });
        let args = read_base_args(&json, main);
        assert!(args.jvm.iter().any(|arg| arg == "-Xmx2G"));
        assert!(args.jvm.iter().any(|arg| arg.contains("java.library.path")));
        assert!(!args.jvm.iter().any(|arg| arg == "-cp" || arg == main));
        assert!(
            args.game
                .windows(2)
                .any(|pair| pair == ["--username", "${auth_player_name}"])
        );
        assert!(!args.game.iter().any(|arg| arg == "--width"), "feature off");
    }

    #[test]
    fn legacy_minecraft_arguments_are_normalized() {
        let json = json!({
            "minecraftArguments":
                "--username ${auth_player_name} --userProperties ${user_properties}"
        });
        let args = read_base_args(&json, "net.minecraft.client.main.Main");
        assert!(args.jvm.iter().any(|arg| arg.contains("java.library.path")));
        assert!(
            args.game
                .windows(2)
                .any(|pair| pair == ["--userProperties", "{}"])
        );
    }
}

fn strip_classpath_and_main(args: Vec<String>, main_class: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip = false;
    for arg in args {
        if skip {
            skip = false;
            continue;
        }
        if arg == "-cp" || arg == "-classpath" {
            skip = true;
            continue;
        }
        if arg == "${classpath}" || arg == main_class {
            continue;
        }
        out.push(arg);
    }
    out
}

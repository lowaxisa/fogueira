//! Namespace `fs` da stdlib Fogo (só drivers `root` aceitos recebem):
//! arquivos relativos à raiz de dados. Extraído da `stdlib.rs` pra
//! manter cada arquivo com uma responsabilidade (RULES.md).

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use super::error::FogoError;
use super::interp::{Env, env_define};
use super::stdlib::{arg, as_string, err, native};
use super::value::Value;
use fogueira_base::languages::{Text, tr_default};

/// Confere se `path` fica dentro de `root` **de verdade** (canônico):
/// a resolução lexical acima não pega symlink/junção dentro da raiz
/// apontando para fora. Sem links, canônico de `path` (ou do ancestral
/// existente mais próximo, p/ destino ainda inexistente) começa com o
/// canônico da raiz.
fn canonical_within(root: &Path, path: &Path) -> bool {
    let Ok(root_canon) = root.canonicalize() else {
        return true;
    };
    let mut cur = Some(path);
    while let Some(candidate) = cur {
        if let Ok(canon) = candidate.canonicalize() {
            return canon.starts_with(&root_canon);
        }
        cur = candidate.parent();
    }
    true
}

/// Resolve caminho relativo do `fs` dentro da raiz: componente absoluto
/// ou `..` é erro (nada fora da raiz de dados); symlink que escapa da
/// raiz também é erro (checagem canônica).
pub(crate) fn fs_resolve(root: &Path, rel: &str) -> Result<PathBuf, FogoError> {
    let mut out = root.to_path_buf();
    for component in Path::new(rel).components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => {
                return Err(err(tr_default(
                    Text::CoreErrorFogoFsOutsideRoot,
                    &[("path", rel.to_string())],
                )));
            }
        }
    }
    if !canonical_within(root, &out) {
        return Err(err(tr_default(
            Text::CoreErrorFogoFsOutsideRoot,
            &[("path", rel.to_string())],
        )));
    }
    Ok(out)
}

pub(crate) fn fs_path_arg(
    root: &Path,
    args: &[Value],
    index: usize,
    ctx: &str,
) -> Result<PathBuf, FogoError> {
    let rel = as_string(arg(args, index, ctx)?, ctx)?;
    fs_resolve(root, &rel)
}

/// Monta o erro de E/S do namespace `fs` localizado (`{ctx}: {path}: {error}`).
fn fs_io_error(ctx: &str, path: &Path, error: std::io::Error) -> String {
    tr_default(
        Text::CoreErrorFogoFsIo,
        &[
            ("ctx", ctx.to_string()),
            ("path", path.display().to_string()),
            ("error", error.to_string()),
        ],
    )
}

fn fs_read(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let path = fs_path_arg(root, &args, 0, "fs.read")?;
    let text = std::fs::read_to_string(&path).map_err(|e| err(fs_io_error("fs.read", &path, e)))?;
    Ok(Value::str(text))
}

fn fs_write(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let path = fs_path_arg(root, &args, 0, "fs.write")?;
    let contents = as_string(arg(&args, 1, "fs.write:")?, "fs.write")?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| err(fs_io_error("fs.write", parent, e)))?;
    }
    std::fs::write(&path, contents).map_err(|e| err(fs_io_error("fs.write", &path, e)))?;
    Ok(Value::Nil)
}

fn fs_list(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let path = fs_path_arg(root, &args, 0, "fs.list")?;
    let entries = std::fs::read_dir(&path).map_err(|e| err(fs_io_error("fs.list", &path, e)))?;
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(Value::list(names.into_iter().map(Value::str).collect()))
}

/// Lista recursiva (relativo a `root`, separador `/`) — "ver a fundo":
/// p/ drivers `runtime` olharem a pasta das JVMs sem poder mexer nela.
fn fs_list_recursive(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let base = fs_path_arg(root, &args, 0, "fs.list_recursive")?;
    let mut out: Vec<String> = Vec::new();
    let mut stack: Vec<(PathBuf, String)> = vec![(base.clone(), String::new())];
    while let Some((dir, prefix)) = stack.pop() {
        // Dir symlinkado para fora da raiz: não desce (a checagem
        // lexical de fs_resolve só cobre o caminho inicial).
        if !canonical_within(root, &dir) {
            continue;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut children: Vec<(PathBuf, String)> = Vec::new();
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let rel = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            children.push((entry.path(), rel.clone()));
            out.push(rel);
        }
        children.sort();
        // Pilha LIFO: empilha reverso p/ sair em ordem.
        for item in children.into_iter().rev() {
            if item.0.is_dir() {
                stack.push(item);
            }
        }
        if out.len() > 4096 {
            break;
        }
    }
    out.sort();
    Ok(Value::list(out.into_iter().map(Value::str).collect()))
}

fn fs_exists(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let path = fs_path_arg(root, &args, 0, "fs.exists")?;
    Ok(Value::Bool(path.exists()))
}

fn fs_mkdir(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let path = fs_path_arg(root, &args, 0, "fs.mkdir")?;
    std::fs::create_dir_all(&path).map_err(|e| err(fs_io_error("fs.mkdir", &path, e)))?;
    Ok(Value::Nil)
}

fn fs_remove(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let path = fs_path_arg(root, &args, 0, "fs.remove")?;
    // `fs.remove("")`/`"."` resolveria para a própria raiz: recusar
    // apagar a árvore inteira (mesmo p/ root, que tem poder total).
    if path.as_path() == root {
        return Err(err(tr_default(Text::CoreErrorFogoFsRemoveRoot, &[])));
    }
    let removed = if path.is_dir() {
        std::fs::remove_dir_all(&path)
    } else {
        std::fs::remove_file(&path)
    };
    removed.map_err(|e| err(fs_io_error("fs.remove", &path, e)))?;
    Ok(Value::Nil)
}

fn fs_rename(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let from = fs_path_arg(root, &args, 0, "fs.rename")?;
    let to = fs_path_arg(root, &args, 1, "fs.rename")?;
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| err(fs_io_error("fs.rename", parent, e)))?;
    }
    std::fs::rename(&from, &to).map_err(|e| {
        err(tr_default(
            Text::CoreErrorFogoFsIo,
            &[
                ("ctx", "fs.rename".to_string()),
                ("path", format!("{} -> {}", from.display(), to.display())),
                ("error", e.to_string()),
            ],
        ))
    })?;
    Ok(Value::Nil)
}

/// Instala o namespace `fs` (arquivos relativos a `root`) no escopo.
/// `read_only` omite write/mkdir/remove/rename (visão das JVMs p/
/// drivers `runtime`: olha fundo, não mexe).
pub fn install_fs(globals: &Env, root: PathBuf, read_only: bool) {
    let mut map = HashMap::new();
    let root_read = root.clone();
    map.insert(
        "read".to_string(),
        native(move |args| fs_read(&root_read, args)),
    );
    let root_list = root.clone();
    map.insert(
        "list".to_string(),
        native(move |args| fs_list(&root_list, args)),
    );
    let root_recursive = root.clone();
    map.insert(
        "list_recursive".to_string(),
        native(move |args| fs_list_recursive(&root_recursive, args)),
    );
    let root_exists = root.clone();
    map.insert(
        "exists".to_string(),
        native(move |args| fs_exists(&root_exists, args)),
    );
    if !read_only {
        let root_write = root.clone();
        map.insert(
            "write".to_string(),
            native(move |args| fs_write(&root_write, args)),
        );
        let root_mkdir = root.clone();
        map.insert(
            "mkdir".to_string(),
            native(move |args| fs_mkdir(&root_mkdir, args)),
        );
        let root_remove = root.clone();
        map.insert(
            "remove".to_string(),
            native(move |args| fs_remove(&root_remove, args)),
        );
        map.insert(
            "rename".to_string(),
            native(move |args| fs_rename(&root, args)),
        );
    }
    env_define(globals, "fs", Value::map(map));
}

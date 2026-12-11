//! Namespace `fs` da stdlib Fogo (só drivers `root` aceitos recebem):
//! arquivos relativos à raiz de dados. Extraído da `stdlib.rs` pra
//! manter cada arquivo com uma responsabilidade (RULES.md).

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use super::error::FogoError;
use super::interp::{Env, env_define};
use super::stdlib::{arg, as_string, err, native};
use super::value::Value;

/// Resolve caminho relativo do `fs` dentro da raiz: componente absoluto
/// ou `..` é erro (nada fora da raiz de dados).
pub(crate) fn fs_resolve(root: &Path, rel: &str) -> Result<PathBuf, FogoError> {
    let mut out = root.to_path_buf();
    for component in Path::new(rel).components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return Err(err(format!("fs: caminho fora da raiz: {rel}"))),
        }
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

fn fs_read(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let path = fs_path_arg(root, &args, 0, "fs.read: caminho")?;
    let text = std::fs::read_to_string(&path)
        .map_err(|e| err(format!("fs.read: {}: {e}", path.display())))?;
    Ok(Value::str(text))
}

fn fs_write(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let path = fs_path_arg(root, &args, 0, "fs.write: caminho")?;
    let contents = as_string(arg(&args, 1, "fs.write:")?, "fs.write: conteúdo")?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| err(format!("fs.write: {}: {e}", parent.display())))?;
    }
    std::fs::write(&path, contents)
        .map_err(|e| err(format!("fs.write: {}: {e}", path.display())))?;
    Ok(Value::Nil)
}

fn fs_list(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let path = fs_path_arg(root, &args, 0, "fs.list: caminho")?;
    let entries =
        std::fs::read_dir(&path).map_err(|e| err(format!("fs.list: {}: {e}", path.display())))?;
    let mut names: Vec<String> = entries
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    Ok(Value::list(names.into_iter().map(Value::str).collect()))
}

fn fs_exists(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let path = fs_path_arg(root, &args, 0, "fs.exists: caminho")?;
    Ok(Value::Bool(path.exists()))
}

fn fs_mkdir(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let path = fs_path_arg(root, &args, 0, "fs.mkdir: caminho")?;
    std::fs::create_dir_all(&path)
        .map_err(|e| err(format!("fs.mkdir: {}: {e}", path.display())))?;
    Ok(Value::Nil)
}

fn fs_remove(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let path = fs_path_arg(root, &args, 0, "fs.remove: caminho")?;
    let removed = if path.is_dir() {
        std::fs::remove_dir_all(&path)
    } else {
        std::fs::remove_file(&path)
    };
    removed.map_err(|e| err(format!("fs.remove: {}: {e}", path.display())))?;
    Ok(Value::Nil)
}

fn fs_rename(root: &Path, args: Vec<Value>) -> Result<Value, FogoError> {
    let from = fs_path_arg(root, &args, 0, "fs.rename: origem")?;
    let to = fs_path_arg(root, &args, 1, "fs.rename: destino")?;
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| err(format!("fs.rename: {}: {e}", parent.display())))?;
    }
    std::fs::rename(&from, &to).map_err(|e| {
        err(format!(
            "fs.rename: {} -> {}: {e}",
            from.display(),
            to.display()
        ))
    })?;
    Ok(Value::Nil)
}

/// Instala o namespace `fs` (arquivos relativos a `root`) no escopo.
/// Chamado na carga só p/ rotinas aceitas — ver `drivers::Driver::load`.
pub fn install_fs(globals: &Env, root: PathBuf) {
    let mut map = HashMap::new();
    let root_read = root.clone();
    map.insert(
        "read".to_string(),
        native(move |args| fs_read(&root_read, args)),
    );
    let root_write = root.clone();
    map.insert(
        "write".to_string(),
        native(move |args| fs_write(&root_write, args)),
    );
    let root_list = root.clone();
    map.insert(
        "list".to_string(),
        native(move |args| fs_list(&root_list, args)),
    );
    let root_exists = root.clone();
    map.insert(
        "exists".to_string(),
        native(move |args| fs_exists(&root_exists, args)),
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
    env_define(globals, "fs", Value::map(map));
}

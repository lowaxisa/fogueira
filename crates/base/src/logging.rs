//! Sistema de log de saída do launcher.
//!
//! Cada execução grava um arquivo de texto em `<raiz>/logs/` com data/hora no
//! nome (`fogueira-20261209-140322.log`), espelhando o console da interface:
//! ações do usuário, instalação, resolução de Java, comando de launch, saída
//! do jogo (stdout/stderr) e erros. Serve para depuração posterior sem reabrir
//! a UI. Se não inicializado, as chamadas são no-op (nunca quebram o app).

use std::fs::File;
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{FogueiraError, Result};
use crate::languages::{Text, tr_default_at};
use crate::paths::Paths;

/// Capacidade do buffer de cada arquivo de log (sessão + espelho).
const BUFFER_CAPACITY: usize = 64 * 1024;
/// Flush a cada N linhas (ou imediatamente em `ERROR`): a cauda não
/// descarregada pode ficar no buffer (até 63 linhas) e se perde num crash —
/// troca aceitável para um log de depuração, que troca dezenas de syscalls
/// por linha por uma escrita só. A abertura/rotação de sessão e o flush
/// explícito esvaziam o buffer.
const FLUSH_EVERY_LINES: usize = 64;

struct LogState {
    files: Vec<BufWriter<File>>,
    lines_since_flush: usize,
    path: Option<PathBuf>,
}

static STATE: OnceLock<Mutex<LogState>> = OnceLock::new();

fn state() -> &'static Mutex<LogState> {
    STATE.get_or_init(|| {
        Mutex::new(LogState {
            files: Vec::new(),
            lines_since_flush: 0,
            path: None,
        })
    })
}

fn flush_guard(guard: &mut LogState) {
    for writer in guard.files.iter_mut() {
        let _ = writer.flush();
    }
    guard.lines_since_flush = 0;
}

/// Esvazia os buffers dos arquivos de log (troca de sessão, tick da GUI e
/// testes que leem o arquivo logo após escrever). O estado é global e nunca
/// é descartado no fim do processo, então sem este flush a cauda bufferizada
/// se perde e sessões curtas deixam o arquivo vazio em disco.
pub fn flush() {
    if let Ok(mut guard) = state().lock() {
        flush_guard(&mut guard);
    }
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { y + 1 } else { y };
    (year, month, day)
}

fn now_parts() -> (String, String) {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let secs = now.as_secs() as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let (hh, mm, ss) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    let date = format!("{year:04}-{month:02}-{day:02}");
    let time = format!("{hh:02}:{mm:02}:{ss:02}.{:03}", now.subsec_millis());
    (date, time)
}

fn stamp_name() -> String {
    let (date, time) = now_parts();
    format!(
        "fogueira-{}-{}.log",
        date.replace('-', ""),
        time.replace(':', "").split('.').next().unwrap_or_default()
    )
}

/// Teto total de logs em disco: ao exceder na abertura, tudo é limpo para
/// recomeçar do zero.
pub const LOG_LIMIT_BYTES: u64 = 10 * 1024 * 1024;

/// Máximo de arquivos de sessão mantidos (os mais antigos são apagados;
/// o espelho contínuo `fogueira.log` não conta nesse limite).
pub const MAX_LOG_FILES: usize = 32;

fn is_session_file(name: &str) -> bool {
    name.starts_with("fogueira-") && name.ends_with(".log")
}

fn enforce_log_limits(dir: &Path, limit_bytes: u64, max_files: usize) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, PathBuf, String, u64)> = Vec::new();
    let mut total = 0u64;
    for entry in entries.flatten() {
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        total += metadata.len();
        let modified = metadata
            .modified()
            .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
        files.push((
            modified,
            entry.path(),
            entry.file_name().to_string_lossy().into_owned(),
            metadata.len(),
        ));
    }
    if total > limit_bytes {
        for (_, path, _, _) in &files {
            let _ = std::fs::remove_file(path);
        }
        return;
    }
    let mut sessions: Vec<&(std::time::SystemTime, PathBuf, String, u64)> = files
        .iter()
        .filter(|(_, _, name, _)| is_session_file(name))
        .collect();
    if sessions.len() > max_files {
        sessions.sort_by_key(|(modified, _, _, _)| *modified);
        let excess = sessions.len() - max_files;
        for (_, path, _, _) in sessions.iter().take(excess) {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Inicia o log numa sessão nova dentro de `<raiz>/logs/`.
/// Chamadas repetidas trocam o arquivo. Retorna o caminho criado.
pub fn init(paths: &Paths) -> Result<PathBuf> {
    let dir = paths.logs();
    std::fs::create_dir_all(&dir).map_err(|e| FogueiraError::io(&dir, e))?;
    enforce_log_limits(&dir, LOG_LIMIT_BYTES, MAX_LOG_FILES);

    let base = dir.join(stamp_name());
    let mut path = base.clone();
    let mut suffix = 1u32;
    while path.exists() {
        let stem = base
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        path = dir.join(format!("{stem}-{suffix}.log"));
        suffix += 1;
    }

    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| FogueiraError::io(&path, e))?;

    // Espelho contínuo: tudo também vai para logs/fogueira.log (acrescenta
    // entre sessões), para nunca depender de adivinhar o arquivo da sessão.
    let stable_path = dir.join("fogueira.log");
    let stable = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&stable_path)
        .ok();

    {
        let mut guard = state().lock().unwrap_or_else(|e| e.into_inner());
        // Troca de sessão: descarrega o buffer anterior antes de fechar.
        flush_guard(&mut guard);
        guard.files = vec![BufWriter::with_capacity(BUFFER_CAPACITY, file)];
        if let Some(stable) = stable {
            guard
                .files
                .push(BufWriter::with_capacity(BUFFER_CAPACITY, stable));
        }
        guard.lines_since_flush = 0;
        guard.path = Some(path.clone());
    }
    info(tr_default_at(
        paths,
        Text::LogStarted,
        &[("path", path.display().to_string())],
    ));
    Ok(path)
}

/// Caminho do arquivo de log da sessão atual, se houver.
pub fn current_path() -> Option<PathBuf> {
    let guard = state().lock().unwrap_or_else(|e| e.into_inner());
    guard.path.clone()
}

fn write(level: &str, message: &str) {
    let (date, time) = now_parts();
    if let Ok(mut guard) = state().lock() {
        for writer in guard.files.iter_mut() {
            let _ = writeln!(writer, "[{date} {time}] [{level}] {message}");
        }
        guard.lines_since_flush += 1;
        if level == "ERROR" || guard.lines_since_flush >= FLUSH_EVERY_LINES {
            flush_guard(&mut guard);
        }
    }
}

pub fn info(message: impl Into<String>) {
    write("INFO", &message.into());
}

pub fn warn(message: impl Into<String>) {
    write("WARN", &message.into());
}

pub fn error(message: impl Into<String>) {
    write("ERROR", &message.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    // O log é estado global por processo: testes que chamam `init` não
    // podem rodar em paralelo.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn init_writes_to_log_file() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("fogueira-log-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::with_root(&root);
        let file = init(&paths).expect("inicia log");
        assert!(file.exists(), "arquivo de log criado");
        assert_eq!(
            file.parent().unwrap(),
            root.join("logs").as_path(),
            "log fica na pasta logs/"
        );
        info("hello log");
        error("algo falhou");
        flush();
        let content = std::fs::read_to_string(&file).expect("lê log");
        assert!(content.contains("hello log"), "INFO gravado: {content}");
        assert!(content.contains("ERROR"), "ERROR gravado: {content}");
        assert!(content.contains("algo falhou"), "mensagem de erro gravada");
        let stable =
            std::fs::read_to_string(root.join("logs/fogueira.log")).expect("lê log contínuo");
        assert!(stable.contains("hello log"), "espelho contínuo: {stable}");
        assert_eq!(current_path(), Some(file.clone()));
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn flush_persists_a_single_info_line() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let root = std::env::temp_dir().join(format!("fogueira-log-flush-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let paths = Paths::with_root(&root);
        let file = init(&paths).expect("inicia log");
        info("linha única sem ERROR");
        flush();
        let content = std::fs::read_to_string(&file).expect("lê log");
        assert!(content.contains("linha única sem ERROR"), "{content}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn size_over_limit_clears_everything() {
        let root = std::env::temp_dir().join(format!("fogueira-log-limit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("logs");
        std::fs::create_dir_all(&dir).expect("cria pasta de logs");
        std::fs::write(dir.join("a.log"), b"0123456789").expect("escreve a.log");
        std::fs::write(dir.join("b.log"), b"0123456789").expect("escreve b.log");

        enforce_log_limits(&dir, 1_000, 32);
        assert!(dir.join("a.log").exists(), "abaixo do limite mantém");

        enforce_log_limits(&dir, 10, 32);
        assert!(!dir.join("a.log").exists(), "acima do limite limpa tudo");
        assert!(!dir.join("b.log").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn keeps_at_most_32_sessions() {
        let root = std::env::temp_dir().join(format!("fogueira-log-count-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("logs");
        std::fs::create_dir_all(&dir).expect("cria pasta de logs");
        std::fs::write(dir.join("fogueira.log"), b"continuo").expect("escreve estável");
        for i in 1..=35 {
            std::fs::write(dir.join(format!("fogueira-20261209-{i:06}.log")), b"x")
                .expect("escreve sessão");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        enforce_log_limits(&dir, u64::MAX, 32);

        assert!(dir.join("fogueira.log").exists(), "espelho contínuo fica");
        assert!(
            !dir.join("fogueira-20261209-000001.log").exists(),
            "mais antiga sai"
        );
        assert!(!dir.join("fogueira-20261209-000003.log").exists());
        assert!(dir.join("fogueira-20261209-000004.log").exists());
        assert!(
            dir.join("fogueira-20261209-000035.log").exists(),
            "mais nova fica"
        );
        let sessions = std::fs::read_dir(&dir)
            .expect("lê pasta")
            .flatten()
            .filter(|entry| is_session_file(&entry.file_name().to_string_lossy()))
            .count();
        assert_eq!(sessions, 32);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn civil_date_matches() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(20_000), (2024, 10, 4));
    }
}

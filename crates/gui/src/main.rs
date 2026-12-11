#![windows_subsystem = "windows"]

//! Aplicação gráfica do Fogueira (Iced).
//!
//! Toda a lógica fica em `fogueira-core`; este binário é apenas a casca de UI.
//! No primeiro uso (exe único), o app se instala numa pasta `fogueira/` ao lado
//! do executável, reabre a cópia de lá e apaga o arquivo original.

mod app;
mod ui;

use iced::Theme;

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let message = fogueira_core::languages::tr_default(
            fogueira_core::languages::Text::LogPanic,
            &[("message", format!("{info}"))],
        );
        fogueira_core::logging::error(&message);
        eprintln!("{message}");
    }));
}

fn main() -> iced::Result {
    schedule_original_delete();
    if portable_bootstrap() {
        return Ok(());
    }
    // Portátil pretendido mas a cópia/reabertura falhou (ex.: cópia em uso):
    // usa a pasta `fogueira/` ao lado do exe como raiz mesmo assim — nunca
    // o diretório de dados do sistema. 100% portátil: zero escrita fora
    // dessa pasta (salvo `FOGUEIRA_NO_PORTABLE=1` explícito, modo dev).
    if portable_intended()
        && !home_set()
        && let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        // SAFETY: só roda no início do main, antes de qualquer thread/janela.
        unsafe { std::env::set_var("FOGUEIRA_HOME", dir.join("fogueira")) };
    }
    install_panic_hook();
    let (pixels, size) = fire_icon(128);
    let icon = iced::window::icon::from_rgba(pixels, size, size).ok();
    iced::application(
        || (app::App::default(), iced::Task::none()),
        app::update,
        app::view,
    )
    .title("Fogueira")
    .theme(|_: &app::App| Theme::Dark)
    // Fontes Noto embutidas (subset p/ os idiomas shipped; licença
    // OFL-1.1 em assets/fonts/OFL.txt) — sem depender da fonte de
    // sistema p/ árabe/CJK/cirílico (o fallback do sistema estourava
    // a cache de glifos do cosmic-text ao abrir o seletor de idioma).
    .font(include_bytes!("../assets/fonts/NotoSans-Regular.ttf") as &[u8])
    .font(include_bytes!("../assets/fonts/NotoNaskhArabic-Regular.ttf") as &[u8])
    .font(include_bytes!("../assets/fonts/NotoSansJP-Regular.ttf") as &[u8])
    .font(include_bytes!("../assets/fonts/NotoSansSC-Regular.ttf") as &[u8])
    .font(include_bytes!("../assets/fonts/NotoSansSymbols2-Regular.ttf") as &[u8])
    .default_font(iced::Font::with_name("Noto Sans"))
    .window(iced::window::Settings {
        size: iced::Size {
            width: 1100.0,
            height: 740.0,
        },
        // Sem moldura/botões do sistema: fechar, maximizar e minimizar
        // são os botões customizados do header (ao lado do X).
        decorations: false,
        // Fechar pela barra de tarefas/Alt+F4 passa pelo mesmo cleanup do
        // botão X (matar o jogo antes de sair), via close_requests().
        exit_on_close_request: false,
        min_size: Some(iced::Size {
            width: 720.0,
            height: 500.0,
        }),
        icon,
        ..Default::default()
    })
    .subscription(app::subscription)
    .run()
}

/// `VAR=1` liga; ausente, vazia, `0`, `false` ou `no` desliga.
fn env_flag(name: &str) -> bool {
    match std::env::var(name) {
        Ok(value) => {
            let value = value.trim().to_ascii_lowercase();
            !value.is_empty() && value != "0" && value != "false" && value != "no"
        }
        Err(_) => false,
    }
}

/// Na cópia portátil: apaga o exe original que a lançou, com retry (o
/// original sai do ar logo depois do spawn e só então libera o arquivo).
/// Substitui o antigo `cmd /C ping & del` interpolado — sem shell, sem
/// escape de path e funciona fora do Windows.
fn schedule_original_delete() {
    let Some(raw) = std::env::var_os("FOGUEIRA_DELETE_AFTER_START") else {
        return;
    };
    // SAFETY: só roda no início do main, antes de qualquer thread/janela.
    unsafe { std::env::remove_var("FOGUEIRA_DELETE_AFTER_START") };
    let path = std::path::PathBuf::from(raw);
    std::thread::spawn(move || {
        for _ in 0..60 {
            if std::fs::remove_file(&path).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}

/// Raiz explícita via `FOGUEIRA_HOME` (vazia conta como ausente):
/// com ela, os dados já têm destino e o bootstrap portátil não
/// copia nem apaga exe nenhum (precedência de `Paths::resolve`).
fn home_set() -> bool {
    std::env::var_os("FOGUEIRA_HOME").is_some_and(|value| !value.is_empty())
}

/// Portátil pretendido: nem desligado por env, nem já rodando de dentro
/// da pasta `fogueira/` (aí a raiz já é essa pasta, ver `Paths::resolve`).
fn portable_intended() -> bool {
    if home_set() || env_flag("FOGUEIRA_NO_PORTABLE") || env_flag("FOGUEIRA_PORTABLE") {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(dir) = exe.parent() else {
        return false;
    };
    !dir.file_name()
        .map(|name| name.eq_ignore_ascii_case("fogueira"))
        .unwrap_or(false)
}

fn portable_bootstrap() -> bool {
    if home_set() || env_flag("FOGUEIRA_NO_PORTABLE") || env_flag("FOGUEIRA_PORTABLE") {
        return false;
    }
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Some(dir) = exe.parent() else {
        return false;
    };
    if dir
        .file_name()
        .map(|name| name.eq_ignore_ascii_case("fogueira"))
        .unwrap_or(false)
    {
        return false;
    }
    let target_dir = dir.join("fogueira");
    if std::fs::create_dir_all(&target_dir).is_err() {
        return false;
    }
    for sub in [
        "users",
        "drivers",
        "drivers/find",
        "drivers/load",
        "drivers/root",
        "drivers/misc",
        "languages",
        "java",
        "libraries",
        "assets",
        "versions",
        "cache",
        "logs",
    ] {
        let _ = std::fs::create_dir_all(target_dir.join(sub));
    }
    let exe_name = exe
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let target_exe = target_dir.join(&exe_name);
    let Ok(src_meta) = std::fs::metadata(&exe) else {
        return false;
    };
    // Precisa (re)copiar se não existe, se o tamanho difere ou se o
    // original é mais novo (mtime sozinho perde para zip com timestamp
    // preservado; tamanho cobre esse caso).
    let needs_copy = match std::fs::metadata(&target_exe) {
        Err(_) => true,
        Ok(dst_meta) => {
            dst_meta.len() != src_meta.len()
                || match (src_meta.modified(), dst_meta.modified()) {
                    (Ok(src_time), Ok(dst_time)) => src_time > dst_time,
                    _ => false,
                }
        }
    };
    if needs_copy {
        // Falha de cópia: roda o original no lugar — nunca lança uma cópia
        // velha/corrompida nem agenda a deleção do exe novo.
        match std::fs::copy(&exe, &target_exe) {
            Ok(copied) if copied == src_meta.len() => {}
            _ => return false,
        }
    }
    if !target_exe.is_file() {
        return false;
    }
    let spawned = std::process::Command::new(&target_exe)
        .env("FOGUEIRA_PORTABLE", "1")
        .env("FOGUEIRA_DELETE_AFTER_START", exe.as_os_str())
        .current_dir(&target_dir)
        .spawn();
    spawned.is_ok()
}

fn fire_color(t: f32) -> (u8, u8, u8) {
    let stops: [(f32, (f32, f32, f32)); 5] = [
        (0.0, (150.0, 20.0, 5.0)),
        (0.35, (220.0, 60.0, 5.0)),
        (0.6, (245.0, 130.0, 10.0)),
        (0.8, (255.0, 200.0, 60.0)),
        (1.0, (255.0, 240.0, 180.0)),
    ];
    for window in stops.windows(2) {
        let (t0, c0) = window[0];
        let (t1, c1) = window[1];
        if t <= t1 {
            let k = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            let mix = |a: f32, b: f32| (a + (b - a) * k).round() as u8;
            return (mix(c0.0, c1.0), mix(c0.1, c1.1), mix(c0.2, c1.2));
        }
    }
    (255, 240, 180)
}

fn fire_icon(size: u32) -> (Vec<u8>, u32) {
    let side = size as f32;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = (x as f32 + 0.5) / side;
            let v = 1.0 - (y as f32 + 0.5) / side;
            let nx = u * 2.0 - 1.0;
            let sway = 0.10 * (v * 5.0).sin() + 0.05 * (v * 11.0).sin();
            let width = (0.62 * (1.0 - v).powf(0.65) * (0.45 + 0.55 * (1.0 - v))).max(0.001);
            let dist = (nx - sway).abs() / width;
            let flicker = 0.06 * (x as f32 * 0.35 + y as f32 * 0.22).sin();
            let temp = (1.0 - v * 0.45 - dist * 0.55 + flicker).clamp(0.0, 1.0);
            let (r, g, b) = fire_color(temp);
            let alpha = if dist >= 1.0 {
                0
            } else {
                ((1.0 - dist).powf(0.35) * 255.0) as u8
            };
            pixels.extend_from_slice(&[r, g, b, alpha]);
        }
    }
    (pixels, size)
}

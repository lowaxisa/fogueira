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
        let message = format!("PANIC: {info}");
        fogueira_core::logging::error(&message);
        eprintln!("{message}");
    }));
}

fn main() -> iced::Result {
    if portable_bootstrap() {
        return Ok(());
    }
    install_panic_hook();
    let (pixels, size) = fire_icon(128);
    let icon = iced::window::icon::from_rgba(pixels, size, size).ok();
    iced::application("Fogueira", app::update, app::view)
        .theme(|_| Theme::Dark)
        .window(iced::window::Settings {
            size: iced::Size {
                width: 1100.0,
                height: 740.0,
            },
            icon,
            ..Default::default()
        })
        .subscription(app::subscription)
        .run()
}

fn portable_bootstrap() -> bool {
    if std::env::var_os("FOGUEIRA_NO_PORTABLE").is_some()
        || std::env::var_os("FOGUEIRA_PORTABLE").is_some()
    {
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
        "sources",
        "loaders",
        "runtimes",
        "games",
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
    let target_stale = match (std::fs::metadata(&exe), std::fs::metadata(&target_exe)) {
        (Ok(src), Ok(dst)) => src
            .modified()
            .ok()
            .zip(dst.modified().ok())
            .map(|(src_time, dst_time)| src_time > dst_time)
            .unwrap_or(false),
        _ => !target_exe.exists(),
    };
    if target_stale {
        let _ = std::fs::copy(&exe, &target_exe);
    }
    let spawned = std::process::Command::new(&target_exe)
        .env("FOGUEIRA_PORTABLE", "1")
        .current_dir(&target_dir)
        .spawn();
    if spawned.is_err() {
        return false;
    }
    let delete = format!("ping 127.0.0.1 -n 4 >NUL & del /F /Q \"{}\"", exe.display());
    let mut cmd = std::process::Command::new("cmd");
    cmd.args(["/C", &delete]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x0800_0000);
    }
    let _ = cmd.spawn();
    true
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

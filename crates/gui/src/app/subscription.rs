//! Subscription de ticks da GUI (250 ms com job, 1000 ms ocioso).
//! Extraído de `app/mod.rs`: responsabilidade única — o relógio da casca.

use std::time::Duration;

use iced::Subscription;

use super::{App, Message};

/// F11 entra/sai da tela cheia (tecla padrão universal para isso).
fn fullscreen_key(
    key: iced::keyboard::Key,
    _modifiers: iced::keyboard::Modifiers,
) -> Option<Message> {
    match key {
        iced::keyboard::Key::Named(iced::keyboard::key::Named::F11) => {
            Some(Message::WindowToggleFullscreen)
        }
        _ => None,
    }
}

pub(crate) fn subscription(state: &App) -> Subscription<Message> {
    // Dois ritmos: com job ativo o Tick de 250 ms mantém progresso e
    // console responsivos; ocioso, 1000 ms corta os rebuilds da view
    // de 4x/s para 1x/s. Nunca `Subscription::none` — as rotinas
    // periódicas dos drivers `root` precisam continuar disparando
    // (o sleep shipped é de 30 s; atraso de até 1 s é aceitável).
    let tick = if state.has_active_jobs() {
        Duration::from_millis(250)
    } else {
        Duration::from_millis(1000)
    };
    Subscription::batch([
        iced::time::every(tick).map(|_| Message::Tick),
        iced::window::close_requests().map(|_| Message::Quit),
        iced::event::listen_with(|event, _status, _window| match event {
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                fullscreen_key(key, modifiers)
            }
            _ => None,
        }),
    ])
}

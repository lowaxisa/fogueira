use iced::widget::{button, column, row, slider, text};
use iced::{Element, Length};

use crate::app::{App, Message};
use crate::ui::{labeled_input, section};

pub(crate) fn settings_page(state: &App) -> Element<'_, Message> {
    column![
        section("Configurações"),
        text("Padrões globais. Cada instância pode sobrescrever na sua página."),
        labeled_input(
            "Provedor de Java:",
            "Ex.: temurin (vazio = padrão)",
            &state.java_provider,
            Message::ProviderChanged,
        ),
        row![
            text("Memória máxima global:"),
            slider(
                512.0..=16384.0,
                state.settings.memory_max_mb as f32,
                Message::MemoryChanged,
            )
            .width(Length::Fixed(320.0)),
            text(format!("{} MiB", state.settings.memory_max_mb)),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center),
        button(text("Salvar preferências")).on_press(Message::SaveSettings),
    ]
    .spacing(12)
    .into()
}

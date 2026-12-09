use iced::widget::{button, column, row, slider, text};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::{labeled_input, section};

pub(crate) fn settings_page(state: &App) -> Element<'_, Message> {
    let provider_label = state.tr("settings.provider");
    let provider_ph = state.tr("settings.provider_ph");

    let mut language_row = row![text(state.tr("settings.language"))].spacing(8);
    for language in &state.languages {
        let marker = if state.selected_language == *language {
            "▶ "
        } else {
            ""
        };
        let label = format!("{marker}{}", language.replace('-', " ").to_lowercase());
        language_row = language_row.push(
            button(text(label).size(16)).on_press(Message::LanguageSelected(language.clone())),
        );
    }
    if state.languages.is_empty() {
        language_row = language_row.push(text(state.tr("settings.no_languages")));
    }

    column![
        section(state.tr("settings.title")),
        text(state.tr("settings.hint")),
        language_row.align_y(Alignment::Center),
        text(state.tr("settings.language_hint")),
        labeled_input(
            provider_label,
            provider_ph,
            &state.java_provider,
            Message::ProviderChanged,
        ),
        row![
            text(state.tr("settings.memory")),
            slider(
                512.0..=16384.0,
                state.settings.memory_max_mb as f32,
                Message::MemoryChanged,
            )
            .width(Length::Fixed(320.0)),
            text(format!("{} MiB", state.settings.memory_max_mb)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        button(text(state.tr("settings.save"))).on_press(Message::SaveSettings),
    ]
    .spacing(12)
    .into()
}

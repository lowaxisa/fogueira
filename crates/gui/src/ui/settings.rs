use fogueira_core::languages::Text;
use iced::widget::{button, column, row, slider, text};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::{labeled_input, section};

pub(crate) fn settings_page(state: &App) -> Element<'_, Message> {
    let provider_label = state.tr(Text::SettingsProvider);
    let provider_ph = state.tr(Text::SettingsProviderPh);

    column![
        section(state.tr(Text::SettingsTitle)),
        text(state.tr(Text::SettingsHint)),
        row![
            text(state.tr(Text::SettingsLanguage)),
            button(text(format!("{} ▾", state.language.display_name())).size(16))
                .on_press(Message::OpenLanguagePicker)
                .width(Length::Fixed(260.0)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        labeled_input(
            provider_label,
            provider_ph,
            &state.java_provider,
            Message::ProviderChanged,
        ),
        row![
            text(state.tr(Text::SettingsMemory)),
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
        button(text(state.tr(Text::SettingsSave))).on_press(Message::SaveSettings),
    ]
    .spacing(12)
    .into()
}

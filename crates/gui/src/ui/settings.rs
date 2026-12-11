use fogueira_core::languages::Text;
use iced::widget::{button, column, row, text};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::{labeled_input, safe_text, section};

pub(crate) fn settings_page(state: &App) -> Element<'_, Message> {
    let provider_label = state.tr(Text::SettingsProvider);
    let provider_ph = state.tr(Text::SettingsProviderPh);

    column![
        section(state.tr(Text::SettingsTitle)),
        text(state.tr(Text::SettingsHint)),
        row![
            text(state.tr(Text::SettingsLanguage)),
            button(text(format!("{} ▾", safe_text(state.language.display_name()))).size(16))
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
        button(text(state.tr(Text::SettingsSave))).on_press(Message::SaveSettings),
        text(state.tr(Text::SettingsForceDriversHint)),
        button(text(state.tr(Text::SettingsForceDrivers))).on_press(Message::ForceRecreateDrivers),
        text(state.tr(Text::SettingsForceLanguagesHint)),
        button(text(state.tr(Text::SettingsForceLanguages)))
            .on_press(Message::ForceRecreateLanguages),
    ]
    .spacing(12)
    .into()
}

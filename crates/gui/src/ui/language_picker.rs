use fogueira_core::languages::{Language, Text};
use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::section;

/// Seletor de idioma estilo Minecraft: busca no topo + lista rolável.
/// Clicar num idioma aplica na hora (persiste e fecha o seletor).
pub(crate) fn language_picker_page(state: &App) -> Element<'_, Message> {
    let search_ph = state.tr(Text::LanguagePickerSearchPh);
    // Lista descoberta do disco em languages/ (meta de cada JSON) —
    // idioma novo do usuário aparece aqui sem recompilar.
    let filtered: Vec<&Language> = state
        .languages
        .iter()
        .filter(|lang| lang.matches_search(&state.language_search))
        .collect();

    let mut list = column![].spacing(4);
    for lang in &filtered {
        let marker = if state.language.id() == lang.id() {
            "> "
        } else {
            ""
        };
        list = list.push(
            button(
                text(format!(
                    "{marker}{}",
                    crate::ui::safe_text(lang.display_name())
                ))
                .size(18),
            )
            .on_press(Message::PickLanguage((*lang).clone()))
            .width(Length::Fill),
        );
    }

    column![
        section(state.tr(Text::LanguagePickerTitle)),
        row![
            text_input(&search_ph, &state.language_search)
                .on_input(Message::LanguageSearchChanged)
                .width(Length::Fixed(380.0)),
            button(text(state.tr(Text::PickerCancel))).on_press(Message::CloseLanguagePicker),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text(state.tr_repl(
            Text::LanguagePickerCount,
            &[
                ("shown", filtered.len().to_string()),
                ("total", state.languages.len().to_string()),
            ],
        )),
        scrollable(list).height(Length::Fill),
    ]
    .spacing(10)
    .into()
}

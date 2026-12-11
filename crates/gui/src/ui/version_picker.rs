use fogueira_core::languages::Text;
use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::{safe_text, section};

pub(crate) fn version_picker_page(state: &App) -> Element<'_, Message> {
    let search_ph = state.tr(Text::PickerSearchPh);
    let filtered =
        fogueira_core::util::filter_version_ids(&state.available_versions, &state.version_search);
    let shown = &filtered[..filtered.len().min(200)];
    let mut list = column![].spacing(4);
    if shown.is_empty() {
        list = list.push(text(if state.versions_loaded {
            state.tr(Text::PickerNone)
        } else {
            state.tr(Text::PickerFailed)
        }));
    }
    for id in shown {
        list = list.push(
            button(text(safe_text(*id)).size(16))
                .on_press(Message::PickVersion((*id).to_string()))
                .width(Length::Fill),
        );
    }
    column![
        section(state.tr(Text::PickerVersionTitle)),
        row![
            text_input(&search_ph, &state.version_search)
                .on_input(Message::VersionSearchChanged)
                .width(Length::Fixed(380.0)),
            button(text(state.tr(Text::PickerCancel))).on_press(Message::CloseVersionPicker),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text(state.tr_repl(
            Text::PickerCount,
            &[
                ("shown", filtered.len().to_string()),
                ("total", state.available_versions.len().to_string()),
            ],
        )),
        scrollable(list).height(Length::Fill),
    ]
    .spacing(10)
    .into()
}

use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Element, Length};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn version_picker_page(state: &App) -> Element<'_, Message> {
    let filtered = fogueira_core::minecraft::filter_version_ids(
        &state.available_versions,
        &state.version_search,
    );
    let shown = &filtered[..filtered.len().min(200)];
    let mut list = column![].spacing(4);
    if shown.is_empty() {
        list = list.push(text(if state.versions_loaded {
            "Nenhuma versão combina com a busca."
        } else {
            "Não foi possível carregar as versões. Confira a conexão e tente de novo."
        }));
    }
    for id in shown {
        list = list.push(
            button(text((*id).to_string()).size(16))
                .on_press(Message::PickVersion((*id).to_string()))
                .width(Length::Fill),
        );
    }
    column![
        section("Escolher versão do Minecraft"),
        row![
            text_input(
                "Pesquisar (ex.: 26, 1.21 ou uma letra)…",
                &state.version_search
            )
            .on_input(Message::VersionSearchChanged)
            .width(Length::Fixed(380.0)),
            button(text("Cancelar")).on_press(Message::CloseVersionPicker),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center),
        text(format!(
            "{} de {} versões",
            filtered.len(),
            state.available_versions.len()
        )),
        scrollable(list).height(Length::Fill),
    ]
    .spacing(10)
    .into()
}

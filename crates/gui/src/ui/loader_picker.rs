use fogueira_core::languages::Text;
use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn loader_picker_page(state: &App) -> Element<'_, Message> {
    let search_ph = state.tr(Text::LoaderPickerSearchPh);
    let filtered = fogueira_core::util::filter_version_ids(
        &state.available_loader_versions,
        &state.loader_search,
    );
    let shown = &filtered[..filtered.len().min(200)];

    let mut list = column![].spacing(4);
    if shown.is_empty() {
        list = list.push(text(if state.loader_versions_rx.is_some() {
            state.tr(Text::LoaderPickerLoading)
        } else {
            state.tr(Text::LoaderPickerNone)
        }));
    }
    for id in shown {
        list = list.push(
            button(text(crate::ui::safe_text(*id)).size(16))
                .on_press(Message::PickLoaderVersion((*id).to_string()))
                .width(Length::Fill),
        );
    }

    let mut kind_row = row![].spacing(8);
    let loaders: Vec<&fogueira_core::drivers::DriverInfo> = state
        .driver_infos
        .iter()
        .filter(|info| info.capabilities.iter().any(|cap| cap == "loader"))
        .collect();
    if loaders.is_empty() {
        kind_row = kind_row.push(text(state.tr(Text::LoaderPickerNoDrivers)));
    }
    for info in loaders {
        let marker = if state.loader_kind == info.id {
            "> "
        } else {
            ""
        };
        kind_row = kind_row.push(
            button(text(format!("{marker}{}", crate::ui::safe_text(&info.name))).size(16))
                .on_press(Message::LoaderKindSelected(info.id.clone())),
        );
    }

    column![
        section(state.tr(Text::LoaderPickerTitle)),
        kind_row,
        row![
            text_input(&search_ph, &state.loader_search)
                .on_input(Message::LoaderSearchChanged)
                .width(Length::Fixed(360.0)),
            button(text(state.tr(Text::PickerCancel))).on_press(Message::CloseLoaderPicker),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text(state.tr_repl(
            Text::LoaderPickerCount,
            &[
                ("shown", filtered.len().to_string()),
                ("total", state.available_loader_versions.len().to_string()),
                ("kind", state.loader_kind.clone()),
            ],
        )),
        scrollable(list).height(Length::Fill),
    ]
    .spacing(10)
    .into()
}

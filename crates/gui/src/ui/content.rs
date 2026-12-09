use iced::widget::{button, column, row, scrollable, text};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn content_page(state: &App) -> Element<'_, Message> {
    let mut col = column![section(state.tr("content.title"))].spacing(10);
    match state.selected.and_then(|index| state.instances.get(index)) {
        Some(instance) => {
            col = col.push(text(state.tr_repl(
                "instances.row",
                &[
                    ("name", instance.name.clone()),
                    ("version", instance.game_version.clone()),
                ],
            )));
        }
        None => {
            col = col.push(text(state.tr("explore.dest_none")));
        }
    }
    col = col.push(
        row![
            button(text(state.tr("content.refresh"))).on_press(Message::RefreshContent),
            text(state.tr_repl(
                "content.count",
                &[("count", state.installed_content.len().to_string())],
            )),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    );

    let mut list = column![].spacing(6);
    if state.installed_content.is_empty() {
        list = list.push(text(state.tr("content.empty")));
    }
    for item in &state.installed_content {
        let status = if item.enabled {
            state.tr("content.status_on")
        } else {
            state.tr("content.status_off")
        };
        let version = item
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.version.as_deref())
            .unwrap_or("");
        let line = state.tr_repl(
            "content.line",
            &[
                ("name", item.display_name.clone()),
                ("kind", item.kind.as_str().to_string()),
                ("version", version.to_string()),
                ("status", status),
            ],
        );
        list = list.push(
            row![
                text(line).width(Length::Fill),
                button(text(if item.enabled {
                    state.tr("content.toggle_off")
                } else {
                    state.tr("content.toggle_on")
                }))
                .on_press(Message::ToggleContent(item.key())),
                button(text(state.tr("content.update")))
                    .on_press(Message::UpdateContent(item.key())),
                button(text(state.tr("common.delete")))
                    .on_press(Message::DeleteContent(item.key())),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    col.push(scrollable(list).height(Length::Fill)).into()
}

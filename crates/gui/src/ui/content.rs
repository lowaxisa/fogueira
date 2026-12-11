use fogueira_core::languages::Text;
use iced::widget::{button, column, row, scrollable, text};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn content_page(state: &App) -> Element<'_, Message> {
    let mut col = column![section(state.tr(Text::ContentTitle))].spacing(10);
    match state.selected.and_then(|index| state.instances.get(index)) {
        Some(instance) => {
            col = col.push(text(state.tr_repl(
                Text::InstancesRow,
                &[
                    ("name", instance.name.clone()),
                    ("version", instance.game_version.clone()),
                ],
            )));
        }
        None => {
            col = col.push(text(state.tr(Text::ExploreDestNone)));
        }
    }
    col = col.push(
        row![
            button(text(state.tr(Text::ContentRefresh))).on_press(Message::RefreshContent),
            text(state.tr_repl(
                Text::ContentCount,
                &[("count", state.installed_content.len().to_string())],
            )),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    );

    let mut list = column![].spacing(6);
    if state.installed_content.is_empty() {
        list = list.push(text(state.tr(Text::ContentEmpty)));
    }
    for item in &state.installed_content {
        let status = if item.enabled {
            state.tr(Text::ContentStatusOn)
        } else {
            state.tr(Text::ContentStatusOff)
        };
        let version = item
            .metadata
            .as_ref()
            .and_then(|metadata| metadata.version.as_deref())
            .unwrap_or("");
        let outdated = state.content_updates.contains_key(&item.key());
        let kind_label = state.tr(match item.kind {
            fogueira_core::sources::ContentKind::Mod => Text::ExploreKindMod,
            fogueira_core::sources::ContentKind::Resourcepack => Text::ExploreKindResourcepack,
            fogueira_core::sources::ContentKind::Shader => Text::ExploreKindShader,
            fogueira_core::sources::ContentKind::Datapack => Text::ExploreKindDatapack,
            fogueira_core::sources::ContentKind::Modpack => Text::ExploreKindModpack,
        });
        let mut line = state.tr_repl(
            Text::ContentLine,
            &[
                ("name", item.display_name.clone()),
                ("kind", kind_label),
                ("version", version.to_string()),
                ("status", status),
            ],
        );
        if outdated {
            line = format!("{line} · {}", state.tr(Text::ContentOutdated));
        }
        let mut buttons = row![
            text(line).width(Length::Fill),
            button(text(if item.enabled {
                state.tr(Text::ContentToggleOff)
            } else {
                state.tr(Text::ContentToggleOn)
            }))
            .on_press(Message::ToggleContent(item.key())),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        // Atualizar só existe quando a checagem encontrou versão nova.
        if outdated {
            buttons = buttons.push(
                button(text(state.tr(Text::ContentUpdate)))
                    .on_press(Message::UpdateContent(item.key())),
            );
        }
        buttons = buttons.push(
            button(text(state.tr(Text::CommonDelete))).on_press(Message::DeleteContent(item.key())),
        );
        list = list.push(buttons);
    }
    col.push(scrollable(list).height(Length::Fill)).into()
}

use fogueira_core::languages::Text;
use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::{safe_text, section};

pub(crate) fn explore_page(state: &App) -> Element<'_, Message> {
    let search_ph = state.tr(Text::ExploreSearchPh);
    let mut col = column![section(state.tr(Text::ExploreTitle))].spacing(10);

    let sources: Vec<&fogueira_core::drivers::DriverInfo> = state
        .driver_infos
        .iter()
        .filter(|info| {
            info.capabilities
                .iter()
                .any(|capability| capability == "source")
        })
        .collect();
    let mut source_row = row![].spacing(8);
    if sources.is_empty() {
        source_row = source_row.push(text(state.tr(Text::ExploreNoSource)));
    }
    for info in sources {
        let marker = if state.explore_source == info.id {
            "> "
        } else {
            ""
        };
        source_row = source_row.push(
            button(text(format!("{marker}{}", safe_text(&info.name))).size(16))
                .on_press(Message::ExploreSourceChanged(info.id.clone())),
        );
    }
    col = col.push(source_row);

    let mut kind_row = row![].spacing(8);
    let source_kinds: Vec<String> = state
        .driver_infos
        .iter()
        .find(|info| info.id == state.explore_source)
        .map(|info| {
            info.kinds
                .iter()
                .filter(|kind| fogueira_core::sources::ContentKind::from_name(kind).is_some())
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let kinds: Vec<String> = if source_kinds.is_empty() {
        fogueira_core::sources::ContentKind::ALL
            .iter()
            .map(|kind| kind.as_str().to_string())
            .collect()
    } else {
        source_kinds
    };
    for kind in &kinds {
        let marker = if state.explore_kind == *kind {
            "> "
        } else {
            ""
        };
        let label = state.tr(match fogueira_core::sources::ContentKind::from_name(kind) {
            Some(fogueira_core::sources::ContentKind::Mod) => Text::ExploreKindMod,
            Some(fogueira_core::sources::ContentKind::Resourcepack) => {
                Text::ExploreKindResourcepack
            }
            Some(fogueira_core::sources::ContentKind::Shader) => Text::ExploreKindShader,
            Some(fogueira_core::sources::ContentKind::Datapack) => Text::ExploreKindDatapack,
            Some(fogueira_core::sources::ContentKind::Modpack) => Text::ExploreKindModpack,
            None => Text::ExploreKindMod,
        });
        kind_row = kind_row.push(
            button(text(format!("{marker}{label}")).size(16))
                .on_press(Message::ExploreKindChanged(kind.clone())),
        );
    }
    col = col.push(kind_row);

    col = col.push(
        row![
            text_input(&search_ph, &state.explore_query)
                .on_input(Message::ExploreQueryChanged)
                .width(Length::Fixed(360.0)),
            button(text(state.tr(Text::ExploreSearch)).size(16)).on_press(Message::SearchClicked),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    );

    match state.selected.and_then(|index| state.instances.get(index)) {
        Some(instance) => {
            let loader = if instance.loader.is_default() {
                state.tr(Text::CommonVanilla)
            } else {
                instance.loader.label()
            };
            col = col.push(text(state.tr_repl(
                Text::ExploreDestLine,
                &[
                    ("name", instance.name.clone()),
                    ("version", instance.game_version.clone()),
                    ("loader", loader),
                ],
            )));
        }
        None => {
            col = col.push(text(state.tr(Text::ExploreDestNone)));
        }
    }

    let mut results = column![].spacing(4);
    if state.explore_results.is_empty() {
        results = results.push(text(state.tr(Text::ExploreEmptyResults)));
    }
    for hit in &state.explore_results {
        let marker = if state.explore_selected.as_deref() == Some(hit.id.as_str()) {
            "> "
        } else {
            ""
        };
        let author = hit.author.as_deref().unwrap_or("?");
        let label = format!(
            "{marker}{}",
            state.tr_repl(
                Text::ExploreResultLine,
                &[
                    ("name", hit.name.clone()),
                    ("author", author.to_string()),
                    ("downloads", hit.downloads.to_string()),
                ],
            )
        );
        results = results.push(
            button(text(label).size(16))
                .on_press(Message::ProjectSelected(hit.id.clone()))
                .width(Length::Fill),
        );
    }
    col = col.push(scrollable(results).height(Length::Fixed(180.0)));

    // Paginação: posição 1-based sobre o total de hits da última busca.
    let page_size = crate::app::EXPLORE_PAGE_SIZE;
    let pages = state.explore_total.div_ceil(page_size).max(1);
    let current = (state.explore_offset / page_size) + 1;
    let mut prev_button = button(text(state.tr(Text::ExplorePagePrev)).size(16));
    if state.explore_offset > 0 {
        prev_button = prev_button.on_press(Message::ExplorePagePrev);
    }
    let mut next_button = button(text(state.tr(Text::ExplorePageNext)).size(16));
    if state.explore_offset + page_size < state.explore_total {
        next_button = next_button.on_press(Message::ExplorePageNext);
    }
    col = col.push(
        row![
            prev_button,
            text(state.tr_repl(
                Text::ExplorePageInfo,
                &[
                    ("current", current.to_string()),
                    ("total", pages.to_string()),
                ],
            )),
            next_button,
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    );

    col = col.push(text(state.tr(Text::ExploreVersionsTitle)).size(18));
    let mut versions = column![].spacing(4);
    if state.explore_versions.is_empty() {
        versions = versions.push(text(state.tr(Text::ExploreVersionsEmpty)));
    }
    for version in &state.explore_versions {
        let file_label = version
            .primary_file()
            .map(|file| file.filename.clone())
            .unwrap_or_default();
        versions = versions.push(
            row![
                text(crate::ui::safe_text(&format!(
                    "{} ({file_label})",
                    version.name
                )))
                .width(Length::Fill),
                button(text(state.tr(Text::ExploreInstall)))
                    .on_press(Message::InstallContentVersion(version.id.clone())),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    col.push(scrollable(versions).height(Length::Fill)).into()
}

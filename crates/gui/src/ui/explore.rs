use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn explore_page(state: &App) -> Element<'_, Message> {
    let search_ph = state.tr("explore.search_ph");
    let mut col = column![section(state.tr("explore.title"))].spacing(10);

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
        source_row = source_row.push(text(state.tr("explore.no_source")));
    }
    for info in sources {
        let marker = if state.explore_source == info.id {
            "▶ "
        } else {
            ""
        };
        source_row = source_row.push(
            button(text(format!("{marker}{}", info.name)).size(16))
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
        ["mod", "resourcepack", "shader", "datapack", "modpack"]
            .iter()
            .map(|kind| kind.to_string())
            .collect()
    } else {
        source_kinds
    };
    for kind in &kinds {
        let marker = if state.explore_kind == *kind {
            "▶ "
        } else {
            ""
        };
        let label = state.tr(&format!("explore.kind.{kind}"));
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
            button(text(state.tr("explore.search")).size(16)).on_press(Message::SearchClicked),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    );

    match state.selected.and_then(|index| state.instances.get(index)) {
        Some(instance) => {
            let loader = if instance.loader.is_vanilla() {
                state.tr("common.vanilla")
            } else {
                instance.loader.label()
            };
            col = col.push(text(state.tr_repl(
                "explore.dest_line",
                &[
                    ("name", instance.name.clone()),
                    ("version", instance.game_version.clone()),
                    ("loader", loader),
                ],
            )));
        }
        None => {
            col = col.push(text(state.tr("explore.dest_none")));
        }
    }

    let mut results = column![].spacing(4);
    if state.explore_results.is_empty() {
        results = results.push(text(state.tr("explore.empty_results")));
    }
    for hit in &state.explore_results {
        let marker = if state.explore_selected.as_deref() == Some(hit.id.as_str()) {
            "▶ "
        } else {
            ""
        };
        let author = hit.author.as_deref().unwrap_or("?");
        let label = format!(
            "{marker}{}",
            state.tr_repl(
                "explore.result_line",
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

    col = col.push(text(state.tr("explore.versions_title")).size(18));
    let mut versions = column![].spacing(4);
    if state.explore_versions.is_empty() {
        versions = versions.push(text(state.tr("explore.versions_empty")));
    }
    for version in &state.explore_versions {
        let file_label = version
            .primary_file()
            .map(|file| file.filename.clone())
            .unwrap_or_default();
        versions = versions.push(
            row![
                text(format!("{} ({file_label})", version.name)).width(Length::Fill),
                button(text(state.tr("explore.install")))
                    .on_press(Message::InstallContentVersion(version.id.clone())),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    col.push(scrollable(versions).height(Length::Fill)).into()
}

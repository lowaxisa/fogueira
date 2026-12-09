use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::{labeled_input, section};

pub(crate) fn instances_page(state: &App) -> Element<'_, Message> {
    if state.editing.is_some() {
        return instance_edit_page(state);
    }
    let name_ph = state.tr("instances.name_ph");
    let mut col = column![section(state.tr("instances.title"))].spacing(10);
    match state.active_account() {
        Some(account) => {
            col = col.push(text(
                state.tr_repl("instances.of_user", &[("name", account.username.clone())]),
            ));
        }
        None => {
            col = col.push(text(state.tr("instances.need_user")));
        }
    }
    col = col.push(
        row![
            text(state.tr("instances.name_label")),
            text_input(&name_ph, &state.new_name)
                .on_input(Message::InstanceNameChanged)
                .width(Length::Fixed(200.0)),
            text(state.tr("instances.version_label")),
            button(text(state.tr_repl(
                "version.button",
                &[("version", state.new_version.clone())],
            )))
            .on_press(Message::OpenVersionPicker)
            .width(Length::Fixed(220.0)),
            button(text(state.tr_repl(
                "loader.button",
                &[(
                    "label",
                    if state.new_loader.is_empty() {
                        state.tr("common.vanilla")
                    } else {
                        state.new_loader.clone()
                    },
                )],
            )))
            .on_press(Message::OpenLoaderPicker)
            .width(Length::Fixed(230.0)),
            button(text(state.tr("instances.create"))).on_press(Message::CreateInstance),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    );

    let mut list = column![].spacing(6);
    if state.instances.is_empty() {
        list = list.push(text(state.tr("instances.empty")));
    }
    for (index, instance) in state.instances.iter().enumerate() {
        let marker = if state.selected == Some(index) {
            "▶ "
        } else {
            ""
        };
        let row_label = format!(
            "{marker}{}",
            state.tr_repl(
                "instances.row",
                &[
                    ("name", instance.name.clone()),
                    ("version", instance.game_version.clone()),
                ],
            )
        );
        list = list.push(
            row![
                button(text(row_label))
                    .on_press(Message::SelectInstance(instance.id))
                    .width(Length::Fill),
                button(text(state.tr("common.edit"))).on_press(Message::EditInstance(instance.id)),
                button(text(state.tr("common.delete")))
                    .on_press(Message::DeleteInstance(instance.id)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    col.push(scrollable(list).height(Length::Fill)).into()
}

pub(crate) fn instance_edit_page(state: &App) -> Element<'_, Message> {
    let name = state
        .selected
        .and_then(|index| state.instances.get(index))
        .map(|instance| instance.name.clone())
        .unwrap_or_default();
    let name_label = state.tr("edit.name");
    let name_ph = state.tr("edit.name_ph");
    let memory_label = state.tr("edit.memory");
    let memory_ph = state.tr("edit.memory_ph");
    let java_major_label = state.tr("edit.java_major");
    let java_major_ph = state.tr("edit.java_major_ph");
    let java_path_label = state.tr("edit.java_path");
    let java_path_ph = state.tr("edit.java_path_ph");
    column![
        section(state.tr("edit.title")),
        text(state.tr_repl("edit.editing", &[("name", name)])),
        labeled_input(
            name_label,
            name_ph,
            &state.edit_name,
            Message::EditNameChanged,
        ),
        row![
            text(state.tr("edit.version")).width(Length::Fixed(220.0)),
            button(text(state.tr_repl(
                "version.button",
                &[("version", state.edit_version.clone())],
            )))
            .on_press(Message::OpenVersionPicker)
            .width(Length::Fixed(220.0)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        row![
            text(state.tr("edit.loader")).width(Length::Fixed(220.0)),
            button(text(state.tr_repl(
                "loader.button",
                &[(
                    "label",
                    if state.edit_loader.is_empty() {
                        state.tr("common.vanilla")
                    } else {
                        state.edit_loader.clone()
                    },
                )],
            )))
            .on_press(Message::OpenLoaderPicker)
            .width(Length::Fixed(320.0)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        text(state.tr("edit.hint")),
        labeled_input(
            memory_label,
            memory_ph,
            &state.edit_memory,
            Message::EditMemoryChanged,
        ),
        labeled_input(
            java_major_label,
            java_major_ph,
            &state.edit_java_major,
            Message::EditJavaMajorChanged,
        ),
        labeled_input(
            java_path_label,
            java_path_ph,
            &state.edit_java_path,
            Message::EditJavaPathChanged,
        ),
        row![
            button(text(state.tr("edit.save"))).on_press(Message::SaveInstanceConfig),
            button(text(state.tr("edit.back"))).on_press(Message::CloseEditor),
        ]
        .spacing(10),
    ]
    .spacing(12)
    .into()
}

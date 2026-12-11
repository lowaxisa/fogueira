use fogueira_core::languages::Text;
use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::{labeled_input, section};

pub(crate) fn instances_page(state: &App) -> Element<'_, Message> {
    if state.editing.is_some() {
        return instance_edit_page(state);
    }
    let name_ph = state.tr(Text::InstancesNamePh);
    let mut col = column![section(state.tr(Text::InstancesTitle))].spacing(10);
    match state.active_account() {
        Some(account) => {
            col = col.push(text(
                state.tr_repl(Text::InstancesOfUser, &[("name", account.username.clone())]),
            ));
        }
        None => {
            col = col.push(text(state.tr(Text::InstancesNeedUser)));
        }
    }
    col = col.push(
        row![
            text(state.tr(Text::InstancesNameLabel)),
            text_input(&name_ph, &state.new_name)
                .on_input(Message::InstanceNameChanged)
                .width(Length::Fixed(200.0)),
            text(state.tr(Text::InstancesVersionLabel)),
            button(text(state.tr_repl(
                Text::VersionButton,
                &[("version", state.new_version.clone())],
            )))
            .on_press(Message::OpenVersionPicker)
            .width(Length::Fixed(220.0)),
            button(text(state.tr_repl(
                Text::LoaderButton,
                &[(
                    "label",
                    if state.new_loader.is_empty() {
                        state.tr(Text::CommonVanilla)
                    } else {
                        state.new_loader.clone()
                    },
                )],
            )))
            .on_press(Message::OpenLoaderPicker)
            .width(Length::Fixed(230.0)),
            button(text(state.tr(Text::InstancesCreate))).on_press(Message::CreateInstance),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    );

    let mut list = column![].spacing(6);
    if state.instances.is_empty() {
        list = list.push(text(state.tr(Text::InstancesEmpty)));
    }
    for (index, instance) in state.instances.iter().enumerate() {
        let marker = if state.selected == Some(index) {
            "> "
        } else {
            ""
        };
        let row_label = format!(
            "{marker}{}",
            state.tr_repl(
                Text::InstancesRow,
                &[
                    ("name", instance.name.clone()),
                    ("version", instance.game_version.clone()),
                ],
            )
        );
        list = list.push(
            row![
                button(text(row_label))
                    .on_press(Message::SelectInstance(instance.folder_name()))
                    .width(Length::Fill),
                button(text(state.tr(Text::CommonEdit)))
                    .on_press(Message::EditInstance(instance.folder_name())),
                button(text(state.tr(Text::CommonDelete)))
                    .on_press(Message::DeleteInstance(instance.folder_name())),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    col.push(scrollable(list).height(Length::Fill)).into()
}

pub(crate) fn instance_edit_page(state: &App) -> Element<'_, Message> {
    let name = state
        .editing
        .as_ref()
        .and_then(|folder| {
            state
                .instances
                .iter()
                .find(|instance| instance.folder_name() == folder.as_str())
        })
        .or_else(|| state.selected.and_then(|index| state.instances.get(index)))
        .map(|instance| instance.name.clone())
        .unwrap_or_default();
    let name_label = state.tr(Text::EditName);
    let name_ph = state.tr(Text::EditNamePh);
    let java_major_label = state.tr(Text::EditJavaMajor);
    let java_major_ph = state.tr(Text::EditJavaMajorPh);
    let java_path_label = state.tr(Text::EditJavaPath);
    let java_path_ph = state.tr(Text::EditJavaPathPh);
    let java_args_label = state.tr(Text::EditJavaArgs);
    let java_args_ph = state.tr(Text::EditJavaArgsPh);
    column![
        section(state.tr(Text::EditTitle)),
        text(state.tr_repl(Text::EditEditing, &[("name", name)])),
        labeled_input(
            name_label,
            name_ph,
            &state.edit_name,
            Message::EditNameChanged,
        ),
        row![
            text(state.tr(Text::EditVersion)).width(Length::Fixed(220.0)),
            button(text(state.tr_repl(
                Text::VersionButton,
                &[("version", state.edit_version.clone())],
            )))
            .on_press(Message::OpenVersionPicker)
            .width(Length::Fixed(220.0)),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        row![
            text(state.tr(Text::EditLoader)).width(Length::Fixed(220.0)),
            button(text(state.tr_repl(
                Text::LoaderButton,
                &[(
                    "label",
                    if state.edit_loader.is_empty() {
                        state.tr(Text::CommonVanilla)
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
        text(state.tr(Text::EditHint)),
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
        labeled_input(
            java_args_label,
            java_args_ph,
            &state.edit_java_args,
            Message::EditJavaArgsChanged,
        ),
        row![
            button(text(state.tr(Text::EditSave))).on_press(Message::SaveInstanceConfig),
            button(text(state.tr(Text::EditBack))).on_press(Message::CloseEditor),
        ]
        .spacing(10),
    ]
    .spacing(12)
    .into()
}

use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Element, Length};

use crate::app::{App, Message};
use crate::ui::{labeled_input, section};

pub(crate) fn instances_page(state: &App) -> Element<'_, Message> {
    if state.editing.is_some() {
        return instance_edit_page(state);
    }
    let mut col = column![section("Instâncias")].spacing(10);
    match state.active_account() {
        Some(account) => {
            col = col.push(text(format!("do usuário {}", account.username)));
        }
        None => {
            col = col.push(text("Crie um usuário na página Conta para ter instâncias."));
        }
    }
    col = col.push(
        row![
            text("Nome:"),
            text_input("Nome da instância", &state.new_name)
                .on_input(Message::InstanceNameChanged)
                .width(Length::Fixed(200.0)),
            text("Versão:"),
            button(text(format!("{} ▾", state.new_version)).size(16))
                .on_press(Message::OpenVersionPicker)
                .width(Length::Fixed(220.0)),
            button(text("Criar instância")).on_press(Message::CreateInstance),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center),
    );

    let mut list = column![].spacing(6);
    if state.instances.is_empty() {
        list = list.push(text("Nenhuma instância para este usuário."));
    }
    for (index, instance) in state.instances.iter().enumerate() {
        let marker = if state.selected == Some(index) {
            "▶ "
        } else {
            ""
        };
        list = list.push(
            row![
                button(text(format!(
                    "{marker}{} (Minecraft {})",
                    instance.name, instance.game_version
                )))
                .on_press(Message::SelectInstance(instance.id))
                .width(Length::Fill),
                button(text("Editar")).on_press(Message::EditInstance(instance.id)),
                button(text("Excluir")).on_press(Message::DeleteInstance(instance.id)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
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
    column![
        section("Editar instância"),
        text(format!("Editando: {name}")),
        labeled_input(
            "Nome:",
            "Nome da instância",
            &state.edit_name,
            Message::EditNameChanged,
        ),
        row![
            text("Versão:").width(Length::Fixed(220.0)),
            button(text(format!("{} ▾", state.edit_version)).size(16))
                .on_press(Message::OpenVersionPicker)
                .width(Length::Fixed(220.0)),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center),
        text("Vazio nos campos abaixo = usar o padrão global."),
        labeled_input(
            "Memória máxima (MiB):",
            "Ex.: 2048 (vazio = global)",
            &state.edit_memory,
            Message::EditMemoryChanged,
        ),
        labeled_input(
            "Java (versão principal):",
            "Ex.: 17 (vazio = automático)",
            &state.edit_java_major,
            Message::EditJavaMajorChanged,
        ),
        labeled_input(
            "Executável Java:",
            "Caminho do java.exe (vazio = gerenciado)",
            &state.edit_java_path,
            Message::EditJavaPathChanged,
        ),
        row![
            button(text("Salvar configurações")).on_press(Message::SaveInstanceConfig),
            button(text("Voltar")).on_press(Message::CloseEditor),
        ]
        .spacing(10),
    ]
    .spacing(12)
    .into()
}

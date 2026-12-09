use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Element, Length};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn account_page(state: &App) -> Element<'_, Message> {
    let mut col = column![section("Conta (usuário)")].spacing(10);
    col = col.push(
        row![
            text("Novo usuário:"),
            text_input("Nome de jogador", &state.player_name)
                .on_input(Message::PlayerNameChanged)
                .width(Length::Fixed(220.0)),
            button(text("Criar usuário")).on_press(Message::CreateUser),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center),
    );

    col = col.push(text("Usuários existentes (clique em um nome para ativar):"));
    let mut list = column![].spacing(6);
    if state.accounts.is_empty() {
        list = list.push(text("Nenhum usuário ainda."));
    }
    for account in &state.accounts {
        let active = state.active_user == Some(account.id);
        let marker = if active { "▶ " } else { "" };
        list = list.push(
            row![
                button(text(format!(
                    "{marker}{} ({})",
                    account.username,
                    account.uuid()
                )))
                .on_press(Message::ActivateUser(account.id))
                .width(Length::Fixed(420.0)),
                button(text("Excluir")).on_press(Message::DeleteUser(account.id)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        );
    }
    col = col.push(scrollable(list).height(Length::Fixed(220.0)));

    match state.active_account() {
        Some(account) => {
            col = col.push(text(format!(
                "Ativo: {} ({})",
                account.username,
                account.uuid()
            )));
        }
        None => {
            col = col.push(text("Nenhum usuário ativo."));
        }
    }
    col.into()
}

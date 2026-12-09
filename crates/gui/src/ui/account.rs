use fogueira_core::languages::Text;
use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn account_page(state: &App) -> Element<'_, Message> {
    let name_ph = state.tr(Text::AccountNamePh);
    let mut col = column![section(state.tr(Text::AccountTitle))].spacing(10);
    col = col.push(
        row![
            text(state.tr(Text::AccountNewUser)),
            text_input(&name_ph, &state.player_name)
                .on_input(Message::PlayerNameChanged)
                .width(Length::Fixed(220.0)),
            button(text(state.tr(Text::AccountCreate))).on_press(Message::CreateUser),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    );

    col = col.push(text(state.tr(Text::AccountExisting)));
    let mut list = column![].spacing(6);
    if state.accounts.is_empty() {
        list = list.push(text(state.tr(Text::AccountNone)));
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
                button(text(state.tr(Text::CommonDelete)))
                    .on_press(Message::DeleteUser(account.id)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    col = col.push(scrollable(list).height(Length::Fixed(220.0)));

    match state.active_account() {
        Some(account) => {
            col = col.push(text(state.tr_repl(
                Text::AccountActiveLine,
                &[("name", account.username.clone()), ("uuid", account.uuid())],
            )));
        }
        None => {
            col = col.push(text(state.tr(Text::AccountNoneActive)));
        }
    }
    col.into()
}

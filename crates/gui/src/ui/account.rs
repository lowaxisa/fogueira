//! Página Conta: lista mínima (só Editar/Excluir por usuário) e a
//! subpágina de edição, onde o UUID vive censurado atrás do toggle.

use fogueira_core::accounts::{Account, PlayerUuidKind};
use fogueira_core::languages::Text;
use iced::widget::{button, column, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::app::{App, Message};
use crate::ui::{safe_text, section};

pub(crate) fn account_page(state: &App) -> Element<'_, Message> {
    if let Some(editing) = state.editing_user
        && let Some(account) = state.accounts.iter().find(|a| a.id == editing)
    {
        return account_edit_page(state, account);
    }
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
        let active = state.active_user.as_deref() == Some(account.username.as_str());
        let marker = if active { "> " } else { "" };
        list = list.push(
            row![
                text(format!("{marker}{}", safe_text(&account.username)))
                    .width(Length::Fixed(300.0)),
                button(text(state.tr(Text::CommonEdit)))
                    .on_press(Message::OpenUserEditor(account.id)),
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
                Text::AccountActiveLineShort,
                &[("name", account.username.clone())],
            )));
        }
        None => {
            col = col.push(text(state.tr(Text::AccountNoneActive)));
        }
    }
    col.into()
}

fn account_edit_page<'a>(state: &'a App, account: &'a Account) -> Element<'a, Message> {
    let active = state.active_user.as_deref() == Some(account.username.as_str());
    let generated_by = match account.uuid_kind {
        PlayerUuidKind::V3 => Text::AccountUuidGenV3,
        PlayerUuidKind::V4 => Text::AccountUuidGenV4,
        PlayerUuidKind::Custom => Text::AccountUuidCustom,
    };
    // Censurado por padrão: só o toggle revela (e sair desliga sozinho).
    let shown_uuid = if state.show_uuid {
        account.uuid()
    } else {
        "••••••••-••••-••••-••••-••••••••".to_string()
    };
    let uuid_ph = state.tr(Text::AccountCustomUuidPh);

    let mut col = column![
        section(safe_text(&account.username)),
        text(state.tr(generated_by)),
        row![
            text(shown_uuid),
            button(text(state.tr(if state.show_uuid {
                Text::AccountHideUuid
            } else {
                Text::AccountShowUuid
            })))
            .on_press(Message::ToggleShowUuid),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        row![
            button(text(state.tr(Text::AccountRegenerateV4)))
                .on_press(Message::RegenerateUuidV4(account.id)),
            button(text(state.tr(Text::AccountRegenerateV3)))
                .on_press(Message::RegenerateUuidV3(account.id)),
        ]
        .spacing(10),
        row![
            text_input(&uuid_ph, &state.custom_uuid)
                .on_input(Message::CustomUuidChanged)
                .width(Length::Fixed(340.0)),
            button(text(state.tr(Text::AccountSetUuid))).on_press(Message::SetCustomUuid),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    if active {
        col = col.push(text(state.tr_repl(
            Text::AccountActiveLineShort,
            &[("name", account.username.clone())],
        )));
    } else {
        col = col.push(
            button(text(state.tr(Text::AccountActivateUser)).size(16))
                .on_press(Message::ActivateUser(account.id)),
        );
    }
    col.push(button(text(state.tr(Text::EditBack)).size(16)).on_press(Message::CloseUserEditor))
        .into()
}

//! Tela de confirmação de exclusão (substitui a página enquanto pendente).

use fogueira_core::languages::Text;
use iced::widget::{button, column, row, text};
use iced::{Alignment, Element};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn delete_confirm_page<'a>(state: &'a App, label: &'a str) -> Element<'a, Message> {
    column![
        section(state.tr_repl(Text::DeleteConfirmTitle, &[("name", label.to_string())])),
        text(state.tr(Text::DeleteConfirmDesc)),
        row![
            button(text(state.tr(Text::CommonConfirm)).size(16)).on_press(Message::ConfirmDelete),
            button(text(state.tr(Text::CommonCancel)).size(16)).on_press(Message::CancelDelete),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(12)
    .into()
}

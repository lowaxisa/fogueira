pub mod about;
pub mod account;
pub mod confirm;
pub mod console;
pub mod content;
pub mod explore;
pub mod home;
pub mod instances;
pub mod language_picker;
pub mod loader_picker;
pub mod settings;
pub mod version_picker;

use iced::widget::{row, text, text_input};
use iced::{Element, Length};

use crate::app::Message;

pub(crate) fn section(title: String) -> Element<'static, Message> {
    text(title).size(22).into()
}

pub(crate) fn labeled_input<'a>(
    label: String,
    placeholder: String,
    value: &'a str,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    row![
        text(label).width(Length::Fixed(220.0)),
        text_input(&placeholder, value)
            .on_input(on_input)
            .width(Length::Fixed(320.0)),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center)
    .into()
}

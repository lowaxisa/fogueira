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
        text(label).width(Length::Fixed(170.0)),
        text_input(&placeholder, value)
            .on_input(on_input)
            .width(Length::Fill),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center)
    .into()
}

/// Remove caracteres fora da cobertura das fontes embutidas (emoji,
/// Hangul, Indic, técnica): sem isso o cosmic-text cai no fallback de
/// fonte de sistema e pode panicar (glyph_cache overflow). Texto
/// dinâmico (Modrinth, console do jogo, nomes, paths) passa por aqui
/// antes de renderizar; os ranges espelham `.tools/subset_fonts.py`.
pub(crate) fn safe_text(text: &str) -> String {
    text.chars().filter(|c| embedded_char(*c)).collect()
}

fn embedded_char(c: char) -> bool {
    let cp = c as u32;
    cp == 0x09
        || cp == 0x0A
        || matches!(
            cp,
            0x20..=0x7E
                | 0xA0..=0x24F
                | 0x250..=0x2AF
                | 0x2B0..=0x2FF
                | 0x300..=0x36F
                | 0x370..=0x3FF
                | 0x400..=0x52F
                | 0x530..=0x58F
                | 0x590..=0x5FF
                | 0x600..=0x6FF
                | 0x750..=0x77F
                | 0x870..=0x89F
                | 0x8A0..=0x8FF
                | 0x10A0..=0x10FF
                | 0x1C90..=0x1CBF
                | 0x1E00..=0x1EFF
                | 0x1F00..=0x1FFF
                | 0x2000..=0x22FF
                | 0x2300..=0x24FF
                | 0x2500..=0x25FF
                | 0x2600..=0x27BF
                | 0x2900..=0x297F
                | 0x2B00..=0x2BFF
                | 0x2D00..=0x2D2F
                | 0x3000..=0x303F
                | 0x3040..=0x30FF
                | 0x31A0..=0x31BF
                | 0x31F0..=0x31FF
                | 0x3200..=0x33FF
                | 0x3400..=0x4DBF
                | 0x4E00..=0x9FFF
                | 0xFB00..=0xFB4F
                | 0xFB50..=0xFDFF
                | 0xFE00..=0xFE0F
                | 0xFE20..=0xFE2F
                | 0xFE70..=0xFEFF
                | 0xFF00..=0xFF9F
                | 0xFFE0..=0xFFE6
        )
}

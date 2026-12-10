use fogueira_core::languages::Text;
use iced::widget::{column, scrollable, text};
use iced::{Element, Length};

use crate::app::{App, Message};
use crate::ui::section;

/// Licenças de terceiros do grafo de dependências (nome, versão e
/// expressão SPDX), geradas do `cargo metadata` — arquivo único em
/// `LICENSES.md` na raiz do repositório (o mesmo citado no
/// README), incluído aqui para exibição no Sobre.
const LICENSES: &str = include_str!("../../../../LICENSES.md");

pub(crate) fn about_page(state: &App) -> Element<'_, Message> {
    column![
        section(state.tr(Text::AboutTitle)),
        text(state.tr_repl(
            Text::AboutVersion,
            &[("version", env!("CARGO_PKG_VERSION").to_string())],
        ))
        .size(18),
        text(state.tr(Text::AboutNote)),
        text(state.tr(Text::AboutLicenses)).size(18),
        scrollable(text(LICENSES).size(14)).height(Length::Fill),
    ]
    .spacing(12)
    .into()
}

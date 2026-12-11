use fogueira_core::languages::Text;
use iced::widget::{Space, column, scrollable, text};
use iced::{Element, Length};

use crate::app::{App, Message};
use crate::ui::section;

/// Licenças de terceiros do grafo de dependências (nome, versão e
/// expressão SPDX), geradas do `cargo metadata` — arquivo único em
/// `LICENSES.md` na raiz do repositório (o mesmo citado no
/// README), incluído aqui para exibição no Sobre.
const LICENSES: &str = include_str!("../../../../LICENSES.md");

/// Altura aproximada de uma linha a 14px (line-height padrão do iced):
/// usada só para posicionar a janela de linhas renderizadas.
const LINE_H: f32 = 19.0;
const WINDOW_LINES: usize = 80;

pub(crate) fn about_page(state: &App) -> Element<'_, Message> {
    // Janela rolante: renderiza só ~80 linhas em volta do offset (o
    // texto inteiro num parágrafo só travava o layout a cada frame).
    // Espaçadores mantêm a altura total pro scrollbar fazer sentido.
    let lines: Vec<&str> = LICENSES.lines().collect();
    let total = lines.len();
    let first = ((state.about_offset_y / LINE_H) as usize).min(total);
    let start = first.saturating_sub(8);
    let end = (start + WINDOW_LINES).min(total);
    let mut body = column![];
    if start > 0 {
        body = body.push(Space::new().height(Length::Fixed(start as f32 * LINE_H)));
    }
    body = body.push(text(lines[start..end].join("\n")).size(14));
    if end < total {
        body = body.push(Space::new().height(Length::Fixed((total - end) as f32 * LINE_H)));
    }

    column![
        section(state.tr(Text::AboutTitle)),
        text(state.tr_repl(
            Text::AboutVersion,
            &[("version", env!("CARGO_PKG_VERSION").to_string())],
        ))
        .size(18),
        text(state.tr(Text::AboutNote)),
        text(state.tr(Text::AboutLicenses)).size(18),
        scrollable(body)
            .height(Length::Fill)
            .on_scroll(|viewport| Message::AboutScrolled(viewport.absolute_offset().y)),
    ]
    .spacing(12)
    .into()
}

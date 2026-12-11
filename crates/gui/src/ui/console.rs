use fogueira_core::languages::Text;
use iced::widget::{button, column, row, scrollable, text};
use iced::{Element, Length};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn console_page(state: &App) -> Element<'_, Message> {
    // Um parágrafo só com as últimas linhas: 500 widgets de texto
    // custavam o layout inteiro a cada frame.
    let visible_from = state.console.len().saturating_sub(150);
    let body: Element<'_, Message> = if state.console.is_empty() {
        text(state.tr(Text::ConsoleEmpty)).into()
    } else {
        text(state.console[visible_from..].join("\n"))
            .size(14)
            .into()
    };
    let log_path = fogueira_core::logging::current_path()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| state.tr(Text::ConsoleNoLog));
    column![
        section(state.tr(Text::ConsoleTitle)),
        text(state.tr_repl(Text::ConsoleLogFile, &[("path", log_path)])),
        row![
            button(text(state.tr(Text::ConsoleClear))).on_press(Message::ClearConsole),
            button(text(state.tr(Text::ConsoleOpenLogs))).on_press(Message::OpenLogs),
        ]
        .spacing(8),
        scrollable(body).height(Length::Fill).anchor_bottom(),
    ]
    .spacing(10)
    .into()
}

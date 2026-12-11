use fogueira_core::languages::Text;
use iced::widget::{button, column, row, scrollable, text};
use iced::{Element, Length};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn console_page(state: &App) -> Element<'_, Message> {
    let mut lines = column![].spacing(2);
    if state.console.is_empty() {
        lines = lines.push(text(state.tr(Text::ConsoleEmpty)));
    }
    for line in &state.console {
        lines = lines.push(text(crate::ui::safe_text(line)).size(14));
    }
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
        scrollable(lines).height(Length::Fill),
    ]
    .spacing(10)
    .into()
}

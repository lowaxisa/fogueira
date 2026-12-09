use fogueira_core::languages::Text;
use iced::Element;
use iced::widget::{button, column, row, text};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn home_page(state: &App) -> Element<'_, Message> {
    let mut col = column![section(state.tr(Text::HomeTitle))].spacing(10);
    let account_line: Element<'_, Message> = match state.active_account() {
        Some(account) => text(state.tr_repl(
            Text::HomeUserLine,
            &[("name", account.username.clone()), ("uuid", account.uuid())],
        ))
        .into(),
        None => text(state.tr(Text::HomeNoUser)).into(),
    };
    col = col.push(account_line);

    match state.selected.and_then(|index| state.instances.get(index)) {
        Some(instance) => {
            let java = instance
                .java_path
                .clone()
                .unwrap_or_else(|| state.tr(Text::HomeJavaDefault));
            let memory = instance
                .memory_max_mb
                .unwrap_or(state.settings.memory_max_mb);
            col =
                col.push(text(state.tr_repl(
                    Text::HomeInstanceLine,
                    &[
                        ("name", instance.name.clone()),
                        ("version", instance.game_version.clone()),
                    ],
                )))
                .push(text(
                    state.tr_repl(Text::HomeJavaLine, &[("java", java.to_string())]),
                ))
                .push(text(
                    state.tr_repl(Text::HomeMemoryLine, &[("memory", memory.to_string())]),
                ));
        }
        None => {
            col = col.push(text(state.tr(Text::HomeNoInstance)));
        }
    }

    col.push(
        row![
            button(text(state.tr(Text::HomePlay)).size(18)).on_press(Message::Play),
            button(text(state.tr(Text::HomePlaySafe)).size(18)).on_press(Message::PlaySafe),
            button(text(state.tr(Text::HomeStop)).size(18)).on_press(Message::Stop),
        ]
        .spacing(10),
    )
    .push(text(state.tr(Text::HomeHintConsole)))
    .push(text(state.tr(Text::HomeHintSafe)))
    .into()
}

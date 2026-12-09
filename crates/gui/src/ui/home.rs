use iced::Element;
use iced::widget::{button, column, row, text};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn home_page(state: &App) -> Element<'_, Message> {
    let mut col = column![section(state.tr("home.title"))].spacing(10);
    let account_line: Element<'_, Message> = match state.active_account() {
        Some(account) => text(state.tr_repl(
            "home.user_line",
            &[("name", account.username.clone()), ("uuid", account.uuid())],
        ))
        .into(),
        None => text(state.tr("home.no_user")).into(),
    };
    col = col.push(account_line);

    match state.selected.and_then(|index| state.instances.get(index)) {
        Some(instance) => {
            let java = instance
                .java_path
                .clone()
                .unwrap_or_else(|| state.tr("home.java_default"));
            let memory = instance
                .memory_max_mb
                .unwrap_or(state.settings.memory_max_mb);
            col =
                col.push(text(state.tr_repl(
                    "home.instance_line",
                    &[
                        ("name", instance.name.clone()),
                        ("version", instance.game_version.clone()),
                    ],
                )))
                .push(text(
                    state.tr_repl("home.java_line", &[("java", java.to_string())]),
                ))
                .push(text(
                    state.tr_repl("home.memory_line", &[("memory", memory.to_string())]),
                ));
        }
        None => {
            col = col.push(text(state.tr("home.no_instance")));
        }
    }

    col.push(
        row![
            button(text(state.tr("home.play")).size(18)).on_press(Message::Play),
            button(text(state.tr("home.play_safe")).size(18)).on_press(Message::PlaySafe),
            button(text(state.tr("home.stop")).size(18)).on_press(Message::Stop),
        ]
        .spacing(10),
    )
    .push(text(state.tr("home.hint_console")))
    .push(text(state.tr("home.hint_safe")))
    .into()
}

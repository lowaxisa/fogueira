use fogueira_core::languages::Text;
use iced::Element;
use iced::widget::{button, column, text};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn home_page(state: &App) -> Element<'_, Message> {
    let mut col = column![section(state.tr(Text::HomeTitle))].spacing(10);
    let account_line: Element<'_, Message> = match state.active_account() {
        Some(account) => {
            text(state.tr_repl(Text::HomeUserLine, &[("name", account.username.clone())])).into()
        }
        None => text(state.tr(Text::HomeNoUser)).into(),
    };
    col = col.push(account_line);

    match state.selected.and_then(|index| state.instances.get(index)) {
        Some(instance) => {
            let java = instance
                .java_path
                .clone()
                .unwrap_or_else(|| state.tr(Text::HomeJavaDefault));
            col = col
                .push(text(state.tr_repl(
                    Text::HomeInstanceLine,
                    &[
                        ("name", instance.name.clone()),
                        ("version", instance.game_version.clone()),
                    ],
                )))
                .push(text(
                    state.tr_repl(Text::HomeJavaLine, &[("java", java.to_string())]),
                ));
        }
        None => {
            col = col.push(text(state.tr(Text::HomeNoInstance)));
        }
    }

    // Jogar some assim que é apertado (instalando ou jogando); Parar só
    // existe nesse período — os dois nunca aparecem juntos.
    let playing = state.handle.is_some() || state.install_rx.is_some();
    let play_controls: Element<'_, Message> = if playing {
        button(text(state.tr(Text::HomeStop)).size(18))
            .on_press(Message::Stop)
            .into()
    } else {
        button(text(state.tr(Text::HomePlay)).size(18))
            .on_press(Message::Play)
            .into()
    };

    col.push(play_controls)
        .push(text(state.tr(Text::HomeHintConsole)))
        .into()
}

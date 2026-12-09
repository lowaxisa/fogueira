use iced::Element;
use iced::widget::{button, column, row, text};

use crate::app::{App, Message};
use crate::ui::section;

pub(crate) fn home_page(state: &App) -> Element<'_, Message> {
    let mut col = column![section("Início")].spacing(10);
    let account_line: Element<'_, Message> = match state.active_account() {
        Some(account) => text(format!(
            "Usuário: {} ({})",
            account.username,
            account.uuid()
        ))
        .into(),
        None => text("Nenhum usuário. Crie um na página Conta.").into(),
    };
    col = col.push(account_line);

    match state.selected.and_then(|index| state.instances.get(index)) {
        Some(instance) => {
            let java = instance
                .java_path
                .as_deref()
                .unwrap_or("java (padrão/gerenciado)");
            let memory = instance
                .memory_max_mb
                .unwrap_or(state.settings.memory_max_mb);
            col = col
                .push(text(format!(
                    "Instância: {} (Minecraft {})",
                    instance.name, instance.game_version
                )))
                .push(text(format!("Java da instância: {java}")))
                .push(text(format!("Memória efetiva: {memory} MiB")));
        }
        None => {
            col = col.push(text(
                "Nenhuma instância selecionada. Crie uma em Instâncias.",
            ));
        }
    }

    col.push(
        row![
            button(text("Jogar").size(18)).on_press(Message::Play),
            button(text("Parar").size(18)).on_press(Message::Stop),
        ]
        .spacing(10),
    )
    .push(text("A saída do jogo aparece na página Console."))
    .into()
}

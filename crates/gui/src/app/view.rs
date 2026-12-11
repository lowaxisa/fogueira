use super::{App, Message, Page};
use fogueira_core::languages::Text;
use iced::Element;
use iced::Length;
use iced::widget::{Space, button, column, container, image, mouse_area, row, text};

pub(crate) fn view(state: &App) -> Element<'_, Message> {
    // Sem decorações do sistema: minimizar/maximizar/fechar moram aqui,
    // ao lado do X; arrastar a janela é pela barra do topo inteira
    // (mouse_area em volta da linha toda — os botões capturam o próprio
    // clique). Tela cheia é F11 (entra/sai) e esconde os botões daqui.
    let maximize_glyph = if state.window_maximized { "❐" } else { "▢" };
    let mut header_row = row![
        image(state.logo.clone()).width(40).height(40),
        text("Fogueira").size(28),
        Space::new().width(Length::Fill),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);
    if !state.window_fullscreen {
        header_row = header_row
            .push(button(text("−").size(18)).on_press(Message::WindowMinimize))
            .push(button(text(maximize_glyph).size(18)).on_press(Message::WindowToggleMaximize))
            .push(button(text("X").size(18)).on_press(Message::Quit));
    }
    let header = container(mouse_area(header_row).on_press(Message::WindowDragStart)).padding(10);

    let mut nav = column![].spacing(8).padding(12).width(Length::Fixed(200.0));
    for page in Page::ALL {
        let label = if state.page == page {
            format!("> {}", state.tr(page.text()))
        } else {
            state.tr(page.text())
        };
        nav = nav.push(
            button(text(label).size(17))
                .on_press(Message::Navigate(page))
                .width(Length::Fill),
        );
    }
    let nav = column![nav, Space::new().height(Length::Fill)];

    // Páginas por usuário pedem só a conta; Home/Content/Explore pedem
    // instância também — sem usuário ou sem instância, a janela escura
    // explica os dois passos (Explore precisa de um destino para instalar).
    // A Conta nunca entra aqui.
    let missing_user = state.active_account().is_none();
    let mut overlay_text = if matches!(state.page, Page::Home | Page::Content | Page::Explore)
        && (missing_user || state.instances.is_empty())
    {
        Some(Text::MsgCreateInstanceOverlay)
    } else if matches!(state.page, Page::Instances | Page::Settings) && missing_user {
        Some(Text::MsgCreateUserOverlay)
    } else {
        None
    };
    // Conteúdo e Explorar pedem loader que suporte mods (meta `mods` do driver
    // efetivo da instância — vanilla declara false, loaders true): sem suporte,
    // as duas páginas ficam sob o mesmo overlay escuro.
    if overlay_text.is_none()
        && matches!(state.page, Page::Content | Page::Explore)
        && state
            .selected_instance()
            .is_some_and(|instance| !state.loader_supports_mods(&instance))
    {
        overlay_text = Some(Text::MsgModsUnsupported);
    }

    let content: Element<'_, Message> = if let Some(pending) = &state.pending_delete {
        crate::ui::confirm::delete_confirm_page(state, pending.label())
    } else if state.language_picker_open {
        crate::ui::language_picker::language_picker_page(state)
    } else if state.version_picker_open {
        crate::ui::version_picker::version_picker_page(state)
    } else if state.loader_picker_open {
        crate::ui::loader_picker::loader_picker_page(state)
    } else if let Some(overlay_text) = overlay_text {
        // Janela escura por cima de toda a página em vez do conteúdo.
        container(text(state.tr(overlay_text)).size(20))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::Alignment::Center)
            .align_y(iced::Alignment::Center)
            .style(|_| container::Style {
                background: Some(iced::Background::Color(iced::Color::from_rgba(
                    0.0, 0.0, 0.0, 0.72,
                ))),
                ..Default::default()
            })
            .into()
    } else {
        match state.page {
            Page::Home => crate::ui::home::home_page(state),
            Page::Instances => crate::ui::instances::instances_page(state),
            Page::Account => crate::ui::account::account_page(state),
            Page::Settings => crate::ui::settings::settings_page(state),
            Page::Explore => crate::ui::explore::explore_page(state),
            Page::Content => crate::ui::content::content_page(state),
            Page::Console => crate::ui::console::console_page(state),
            Page::About => crate::ui::about::about_page(state),
        }
    };

    let body = row![
        container(nav).height(Length::Fill),
        iced::widget::rule::vertical(1),
        container(content)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .height(Length::Fill);

    // Altura fixa de 1 linha: mensagens longas são truncadas em vez de
    // empurrar o layout para cima.
    let footer = container(
        row![
            text(crate::ui::safe_text(&one_line(&state.status, 110))).width(Length::Fill),
            text(one_line(
                &state.tr_repl(
                    Text::StatusData,
                    &[("path", state.paths.root().display().to_string())],
                ),
                70,
            )),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center),
    )
    .height(Length::Fixed(36.0))
    .padding([8, 12]);

    column![
        header,
        iced::widget::rule::horizontal(1),
        body,
        iced::widget::rule::horizontal(1),
        footer
    ]
    .into()
}

/// Trunca para caber numa linha (com reticências quando corta).
fn one_line(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

use super::{App, Message, Page};
use fogueira_core::languages::Text;
use iced::Element;
use iced::Length;
use iced::widget::{
    Space, button, column, container, horizontal_rule, image, row, text, vertical_rule,
};

pub(crate) fn view(state: &App) -> Element<'_, Message> {
    let header = container(
        row![
            image(state.logo.clone()).width(40).height(40),
            text("Fogueira").size(28),
            Space::with_width(Length::Fill),
            button(text("X").size(18)).on_press(Message::Quit),
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center),
    )
    .padding(10);

    let mut nav = column![].spacing(8).padding(12).width(Length::Fixed(200.0));
    for page in Page::ALL {
        let label = if state.page == page {
            format!("▶ {}", state.tr(page.text()))
        } else {
            state.tr(page.text())
        };
        nav = nav.push(
            button(text(label).size(17))
                .on_press(Message::Navigate(page))
                .width(Length::Fill),
        );
    }
    let nav = column![nav, Space::with_height(Length::Fill)];

    let content: Element<'_, Message> = if state.language_picker_open {
        crate::ui::language_picker::language_picker_page(state)
    } else if state.version_picker_open {
        crate::ui::version_picker::version_picker_page(state)
    } else if state.loader_picker_open {
        crate::ui::loader_picker::loader_picker_page(state)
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
        vertical_rule(1),
        container(content)
            .padding(16)
            .width(Length::Fill)
            .height(Length::Fill),
    ]
    .height(Length::Fill);

    let footer = container(
        row![
            text(state.status.clone()),
            Space::with_width(Length::Fill),
            text(state.tr_repl(
                Text::StatusData,
                &[("path", state.paths.root().display().to_string())],
            )),
        ]
        .spacing(12),
    )
    .padding(8);

    column![header, horizontal_rule(1), body, horizontal_rule(1), footer].into()
}

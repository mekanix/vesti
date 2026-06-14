use iced::{
    Border, Color, Element, Length, Theme, alignment,
    widget::{button, column, container, row, text},
};

pub fn menu_bar<'a, Message>(items: Vec<Element<'a, Message>>) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    container(row(items).spacing(4).align_y(iced::Alignment::Center))
        .padding([4, 8])
        .width(Length::Fill)
        .style(|theme: &Theme| {
            let palette = theme.extended_palette();
            container::Style {
                background: Some(palette.background.weak.color.into()),
                border: Border {
                    color: palette.background.strong.color,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..container::Style::default()
            }
        })
        .into()
}

pub fn menu_button<'a, Message>(label: impl Into<String>, msg: Message) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    let label = label.into();
    button(
        text(label)
            .height(Length::Shrink)
            .align_y(alignment::Vertical::Center),
    )
    .padding([4, 10])
    .style(menu_button_style)
    .on_press(msg)
    .into()
}

pub fn menu_item<'a, Message>(label: impl Into<String>, msg: Message) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    let label = label.into();
    button(
        text(label)
            .height(Length::Shrink)
            .align_y(alignment::Vertical::Center),
    )
    .padding([4, 10])
    .style(menu_item_style)
    .on_press(msg)
    .width(Length::Fill)
    .into()
}

pub fn menu_item_maybe<'a, Message>(
    label: impl Into<String>,
    msg: Option<Message>,
) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    let label = label.into();
    let btn = button(
        text(label)
            .height(Length::Shrink)
            .align_y(alignment::Vertical::Center),
    )
    .padding([4, 10])
    .style(menu_item_style)
    .width(Length::Fill);

    if let Some(msg) = msg {
        btn.on_press(msg).into()
    } else {
        btn.into()
    }
}

pub fn menu_panel<'a, Message>(items: Vec<Element<'a, Message>>) -> Element<'a, Message>
where
    Message: Clone + 'a,
{
    container(column(items).spacing(2).padding(4).width(Length::Fill))
        .width(Length::Fixed(160.0))
        .style(|theme: &Theme| {
            let palette = theme.extended_palette();
            container::Style {
                background: Some(palette.background.weak.color.into()),
                border: Border {
                    color: palette.background.strong.color,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..container::Style::default()
            }
        })
        .into()
}

fn menu_button_style(theme: &Theme, status: button::Status) -> button::Style {
    use button::{Status, Style};

    let palette = theme.extended_palette();
    let base = Style {
        text_color: palette.background.base.text,
        border: Border::default().rounded(4.0),
        ..Style::default()
    };

    match status {
        Status::Active => base.with_background(Color::TRANSPARENT),
        Status::Hovered => base.with_background(palette.primary.weak.color),
        Status::Pressed => base.with_background(palette.primary.strong.color),
        Status::Disabled => base.with_background(Color::from_rgb(0.5, 0.5, 0.5)),
    }
}

fn menu_item_style(theme: &Theme, status: button::Status) -> button::Style {
    use button::{Status, Style};

    let palette = theme.extended_palette();
    let base = Style {
        text_color: palette.background.base.text,
        border: Border::default().rounded(4.0),
        ..Style::default()
    };

    match status {
        Status::Active => base.with_background(Color::TRANSPARENT),
        Status::Hovered => base.with_background(palette.primary.weak.color),
        Status::Pressed => base.with_background(palette.primary.strong.color),
        Status::Disabled => base.with_background(Color::from_rgb(0.5, 0.5, 0.5)),
    }
}

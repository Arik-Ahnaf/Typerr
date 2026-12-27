//! Multiplayer results page from FigCraft (guest 936, host 1372, rows 1007).
//! The race server supplies the results; see `app/online.rs`.
use super::{
    chrome::fitted_size,
    multiplayer::{Event, action, available, placeholder_avatar},
    theme,
};
use crate::app::Message;
use iced::{
    Border, Color, Element, Fill, Font, Padding,
    widget::{Space, column, container, image, responsive, row, scrollable, stack, text},
};

/// Rows visible without scrolling; larger lobbies scroll.
const VISIBLE_ROWS: f32 = 6.;
const ROW_HEIGHT: f32 = 36.;
const BAR_WIDTH: f32 = 200.;

#[derive(Debug, Clone, PartialEq)]
pub struct Racer {
    /// `None` is the local player, shown with their own name and picture.
    pub name: Option<String>,
    pub wpm: u32,
    pub accuracy: u32,
}

/// The design's sample race in placement order.
#[cfg(test)]
pub fn sample() -> Vec<Racer> {
    [
        (132, 98),
        (120, 95),
        (112, 97),
        (104, 93),
        (96, 96),
        (88, 91),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (wpm, accuracy))| Racer {
        name: (index != 1).then(|| "player-name".into()),
        wpm,
        accuracy,
    })
    .collect()
}

/// `start` is `None` for guests, and for the host whether a race can start.
pub fn view<'a>(
    racers: &'a [Racer],
    user_name: &'a str,
    user_avatar: &'a image::Handle,
    start: Option<bool>,
) -> Element<'a, Message> {
    responsive(move |size| {
        let scale = super::sizing::Preset::for_window(size).scale();
        let fastest = racers.iter().map(|racer| racer.wpm).max().unwrap_or(0);
        let rows = scrollable(column(racers.iter().enumerate().map(|(index, racer)| {
            racer_row(index + 1, racer, fastest, user_name, user_avatar, scale)
        })))
        .direction(super::multiplayer::scrollbar(scale))
        .style(super::multiplayer::scrollbar_style(scale))
        .width(616. * scale)
        .height(VISIBLE_ROWS * ROW_HEIGHT * scale);
        let page = stack![
            container(column![headings(scale), rows].spacing(8. * scale))
                .padding(Padding::ZERO.left(50. * scale).top(83. * scale)),
            controls(start, scale),
        ]
        .width(700. * scale)
        .height(400. * scale);
        container(page).center_x(Fill).center_y(Fill).into()
    })
    .into()
}

fn controls(start: Option<bool>, scale: f32) -> Element<'static, Message> {
    let control = |label, event, enabled| {
        let fill = available(theme::palette().control_background, enabled);
        action(label, event, None, fill, [120., 32., 16., 12.], scale)
    };
    container(
        row![
            start.map(|enabled| control("Start", Event::Play, enabled)),
            control("Exit lobby", Event::Leave, true),
        ]
        .spacing(20. * scale),
    )
    .padding(Padding::ZERO.top(334. * scale))
    .center_x(Fill)
    .into()
}

/// The table's columns at the design's offsets, shared by headings and rows.
fn columns<'a>(
    [placement, avatar, name, bar, wpm, accuracy]: [Element<'a, Message>; 6],
    scale: f32,
) -> iced::widget::Row<'a, Message> {
    let gap = |width: f32| Space::new().width(width * scale);
    row![
        gap(12.),
        container(placement).center_x(28. * scale),
        gap(10.),
        container(avatar).width(24. * scale),
        gap(12.),
        container(name).width(132. * scale),
        gap(12.),
        container(bar).width(BAR_WIDTH * scale),
        gap(16.),
        container(wpm).align_right(56. * scale),
        gap(26.),
        container(accuracy).align_right(56. * scale),
    ]
    .width(600. * scale)
    .align_y(iced::Center)
}

fn label<'a>(
    value: impl text::IntoFragment<'a>,
    font: Font,
    size: f32,
    color: Color,
) -> Element<'a, Message> {
    text(value)
        .font(font)
        .size(size)
        .line_height(1.25)
        .wrapping(text::Wrapping::None)
        .color(color)
        .into()
}

fn headings(scale: f32) -> Element<'static, Message> {
    let heading = |value| label(value, theme::FONT, 12. * scale, theme::palette().pending);
    let empty = || Space::new().into();
    // "Player" starts above the avatars rather than above the names.
    stack![
        columns(
            [
                heading("#"),
                empty(),
                empty(),
                empty(),
                heading("WPM"),
                heading("ACC"),
            ],
            scale,
        ),
        container(heading("Player")).padding(Padding::ZERO.left(50. * scale)),
    ]
    .into()
}

fn racer_row<'a>(
    placement: usize,
    racer: &'a Racer,
    fastest: u32,
    user_name: &'a str,
    user_avatar: &'a image::Handle,
    scale: f32,
) -> Element<'a, Message> {
    let palette = theme::palette();
    let local = racer.name.is_none();
    let name = racer.name.as_deref().unwrap_or(user_name);
    let avatar: Element<'_, Message> = if local {
        image(user_avatar.clone())
            .width(24. * scale)
            .height(24. * scale)
            .into()
    } else {
        placeholder_avatar(24. * scale)
    };
    let bar = container(Space::new())
        .width(bar_width(racer.wpm, fastest) * scale)
        .height(10. * scale)
        .style(move |_| container::Style {
            background: Some(if local { palette.blue } else { palette.pending }.into()),
            border: Border::default().rounded(5. * scale),
            ..Default::default()
        });
    let number = |value| label(value, theme::MEDIUM_FONT, 16. * scale, palette.correct);
    container(columns(
        [
            label(
                placement.to_string(),
                theme::PROPORTIONAL_BOLD_FONT,
                16. * scale,
                match placement {
                    1 => palette.yellow,
                    2 => palette.correct,
                    3 => palette.orange,
                    _ => palette.pending,
                },
            ),
            avatar,
            label(
                name,
                theme::PROPORTIONAL_MEDIUM_FONT,
                fitted_size(
                    name,
                    theme::PROPORTIONAL_MEDIUM_FONT,
                    16. * scale,
                    132. * scale,
                ),
                palette.correct,
            ),
            bar.into(),
            number(racer.wpm.to_string()),
            number(format!("{}%", racer.accuracy)),
        ],
        scale,
    ))
    .center_y(ROW_HEIGHT * scale)
    .style(move |_| container::Style {
        background: local.then_some(palette.control_background.into()),
        border: Border::default().rounded(8. * scale),
        ..Default::default()
    })
    .into()
}

/// Bars compare speeds with the fastest racer, whose bar is full width.
fn bar_width(wpm: u32, fastest: u32) -> f32 {
    BAR_WIDTH * wpm as f32 / fastest.max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_match_the_design_and_stay_finite_without_speed() {
        let widths: Vec<_> = sample()
            .iter()
            .map(|racer| bar_width(racer.wpm, 132).round())
            .collect();
        assert_eq!(widths, [200., 182., 170., 158., 145., 133.]);
        assert_eq!(bar_width(0, 0), 0.);
    }
}

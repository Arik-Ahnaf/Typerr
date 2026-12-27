//! Native page chrome; all artwork is compiled into the executable.
use super::theme;
use crate::app::{Message, Mode};
use iced::advanced::text::{self as native_text, Paragraph};
use iced::widget::{
    Space, button, container, image, mouse_area, responsive, row, stack, svg, text, tooltip,
};
use iced::{Element, Fill, Font, Renderer, Size};
use typerr::words;

fn icon(bytes: &'static [u8], width: f32, height: f32) -> svg::Svg<'static> {
    svg(svg::Handle::from_memory(bytes))
        .width(width)
        .height(height)
        .style(|_, _| svg::Style {
            color: Some(theme::palette().correct),
        })
}

fn control(
    bytes: &'static [u8],
    active: bool,
    action: Option<Message>,
    opacity: f32,
    width: f32,
    scale: f32,
) -> Element<'static, Message> {
    let glyph = icon(bytes, 24. * scale, 24. * scale)
        .opacity(opacity)
        .style(move |_, _| svg::Style {
            color: Some(if active {
                theme::palette().correct
            } else {
                theme::palette().pending
            }),
        });
    button(
        container(glyph)
            .center_x(width * scale)
            .center_y(30. * scale),
    )
    .padding(0)
    .on_press_maybe(action)
    .style(|_, _| button::Style::default())
    .into()
}

fn group(
    left: Element<'static, Message>,
    right: Element<'static, Message>,
    opacity: f32,
    padding: f32,
    scale: f32,
) -> Element<'static, Message> {
    container(row![left, right])
        .padding([0., padding * scale])
        .style(move |_| container::Style {
            background: Some(theme::alpha(theme::palette().control_background, opacity).into()),
            border: iced::Border::default().rounded(8. * scale),
            ..Default::default()
        })
        .into()
}

/// Header scale shared by every page, so the branding never changes size when
/// navigating. The typing page is the reference, including its font-size limit.
pub fn header_scale(size: Size, line_height: f32) -> f32 {
    super::sizing::Preset::for_typing(size, line_height).scale()
}

/// Figma header artwork: 38px keyboard, 5px gap, 84px wordmark.
pub fn brand(scale: f32) -> Element<'static, Message> {
    static WORDMARK: std::sync::OnceLock<image::Handle> = std::sync::OnceLock::new();
    let wordmark = WORDMARK.get_or_init(|| {
        let mut pixels =
            ::image::load_from_memory(include_bytes!("../../assets/icons/brand-wordmark.png"))
                .expect("valid bundled wordmark")
                .into_rgba8();
        let color = theme::palette().correct.into_rgba8();
        for pixel in pixels.pixels_mut() {
            pixel.0[..3].copy_from_slice(&color[..3]);
        }
        image::Handle::from_rgba(pixels.width(), pixels.height(), pixels.into_raw())
    });
    container(
        row![
            icon(
                include_bytes!("../../assets/icons/brand-keyboard.svg"),
                38. * scale,
                26. * scale
            ),
            image(wordmark.clone())
                .width(84. * scale)
                .height(26. * scale),
        ]
        .spacing(5. * scale),
    )
    .padding(iced::Padding::ZERO.top(30. + 2. * scale).left(50))
    .into()
}

/// Invisible Home hit target covering the branding.
pub(super) fn home_button(scale: f32) -> iced::widget::Button<'static, Message> {
    button(Space::new().width(127. * scale).height(30. * scale))
        .padding(0)
        .on_press(Message::BackToTyping)
        .style(|_, _| button::Style::default())
}

/// Header icon beside the account name, 24px like the design at scale 1.
fn header_button(
    bytes: &'static [u8],
    tip: &'static str,
    action: Option<Message>,
    opacity: f32,
    height: f32,
    scale: f32,
) -> Element<'static, Message> {
    let size = ICON * scale;
    let glyph = icon(bytes, size, size)
        .opacity(opacity)
        .style(|_, _| svg::Style {
            color: Some(theme::palette().pending),
        });
    tooltip(
        button(container(glyph).center_x(size).center_y(height.max(size)))
            .padding(0)
            .on_press_maybe(action)
            .style(|_, status| button::Style {
                background: matches!(status, button::Status::Hovered | button::Status::Pressed)
                    .then_some(theme::palette().control_background.into()),
                border: iced::Border::default().rounded(4),
                ..Default::default()
            }),
        tip,
        tooltip::Position::Bottom,
    )
    .into()
}

pub(super) fn settings_button(enabled: bool, height: f32, scale: f32) -> Element<'static, Message> {
    header_button(
        include_bytes!("../../assets/icons/fa-cog.svg"),
        "Settings (Ctrl+,)",
        enabled.then_some(Message::OpenSettings),
        1.,
        height,
        scale,
    )
}

/// Typing page only; fades out as the Score page fades in. In a lobby it leaves.
fn multiplayer_button(
    in_lobby: bool,
    enabled: bool,
    opacity: f32,
    height: f32,
    scale: f32,
) -> Element<'static, Message> {
    use super::multiplayer::Event;
    let (artwork, tip, event): (&'static [u8], _, _) = if in_lobby {
        (
            include_bytes!("../../assets/icons/leave.svg"),
            "Leave lobby (Esc)",
            Event::Leave,
        )
    } else {
        (
            include_bytes!("../../assets/icons/multiplayer.svg"),
            "Multiplayer",
            Event::Open,
        )
    };
    header_button(
        artwork,
        tip,
        enabled.then_some(Message::Multiplayer(event)),
        opacity,
        height,
        scale,
    )
}

const ICON: f32 = 24.;
const LEAVE_GAP: f32 = 11.;
const SETTINGS_GAP: f32 = 8.5;

/// Widest account button: it leaves the centered mode controls and Score hint
/// clear even with a 16-character name, and more for the Match-Updater. The
/// margin outside the name does not scale.
fn account_limit(in_lobby: bool, window: f32, scale: f32) -> f32 {
    let clearance = if in_lobby { 200. } else { 162. };
    (window / 2. - 50. - clearance * scale).clamp(70., 200. * scale)
}

/// Width centered in the header between the branding and the account controls
/// of a lobby's pages, with a small gap on both sides.
pub(super) fn lobby_header_room(name: &str, score: bool, window: f32, scale: f32) -> f32 {
    let account = (measured_width(name, theme::USER_FONT, 20. * scale) + 24. * scale)
        .min(account_limit(true, window, scale));
    let icons = if score {
        ICON + SETTINGS_GAP
    } else {
        2. * ICON + LEAVE_GAP + SETTINGS_GAP
    };
    let side = (127. * scale).max(account + icons * scale) + 10. * scale;
    window - 2. * (50. + side)
}

/// Shared Dashboard and Settings entry points, disabled during completion fades.
pub fn scaled_user_name(
    name: &str,
    in_lobby: bool,
    enabled: bool,
    height: f32,
    scale: f32,
    hint_opacity: f32,
) -> Element<'_, Message> {
    responsive(move |size| {
        let width = account_limit(in_lobby, size.width, scale);
        let account = button(
            container(
                text(name)
                    .font(theme::USER_FONT)
                    .size(fitted_size(
                        name,
                        theme::USER_FONT,
                        20. * scale,
                        width - 24. * scale,
                    ))
                    .wrapping(native_text::Wrapping::None)
                    .line_height(1.0),
            )
            .padding([0., 12. * scale])
            .width(iced::Length::Shrink)
            .max_width(width)
            .align_x(iced::Center)
            .center_y(height),
        )
        .padding(0)
        .on_press_maybe(enabled.then_some(Message::Dashboard))
        .style(|_, status| button::Style {
            background: Some(theme::palette().control_background.into()),
            border: iced::Border::default().rounded(8),
            text_color: if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                theme::palette().correct
            } else {
                theme::palette().pending
            },
            ..Default::default()
        });
        let multiplayer = (hint_opacity < 1.).then(|| {
            row![
                multiplayer_button(in_lobby, enabled, 1. - hint_opacity, height, scale),
                Space::new().width(LEAVE_GAP * scale)
            ]
        });
        container(row![
            multiplayer,
            settings_button(enabled, height, scale),
            Space::new().width(SETTINGS_GAP * scale),
            account
        ])
        .padding(iced::Padding::ZERO.top(30).right(50))
        .align_x(iced::Right)
        .width(Fill)
        .into()
    })
    .into()
}

/// Half the restart hint's width at header scale 1, plus a 12px gap.
pub(super) const HINT_CLEARANCE: f32 = (50. + 5. + 141.) * HINT_SIZE / 2. + 12.;
const HINT_SIZE: f32 = 1.2;

/// The restart hint belongs to the shared header and scales with the branding.
pub fn restart_hint(opacity: f32, header_scale: f32) -> Element<'static, Message> {
    let scale = HINT_SIZE * header_scale;
    let key = container(
        text("Tab")
            .font(theme::SEMIBOLD_FONT)
            .size(16. * scale)
            .line_height(1.0)
            .color(theme::alpha(theme::palette().background, opacity)),
    )
    .center_x(50. * scale)
    .center_y(25. * scale)
    .style(move |_| container::Style {
        background: Some(theme::alpha(theme::palette().pending, opacity).into()),
        border: iced::Border::default().rounded(8. * scale),
        ..Default::default()
    });
    let label = text("to start a new test")
        .font(theme::SEMIBOLD_FONT)
        .size(fitted_size(
            "to start a new test",
            theme::SEMIBOLD_FONT,
            16. * scale,
            141. * scale,
        ))
        .wrapping(native_text::Wrapping::None)
        .line_height(1.0)
        .color(theme::alpha(theme::palette().pending, opacity));
    container(
        row![
            key,
            container(label).width(141. * scale).center_y(25. * scale)
        ]
        .spacing(5. * scale),
    )
    .padding(iced::Padding::ZERO.top(30))
    .center_x(Fill)
    .into()
}

pub fn header(
    mode: Mode,
    options: words::Options,
    amount_picker: Option<Mode>,
    opacity: f32,
    enabled: bool,
    scale: f32,
) -> Element<'static, Message> {
    let controls = row![
        group(
            control(
                include_bytes!("../../assets/icons/punctuation.svg"),
                options.punctuation,
                enabled.then_some(Message::TogglePunctuation),
                opacity,
                35.,
                scale
            ),
            control(
                include_bytes!("../../assets/icons/numbers.svg"),
                options.numbers,
                enabled.then_some(Message::ToggleNumbers),
                opacity,
                35.,
                scale
            ),
            opacity,
            5.,
            scale,
        ),
        group(
            mode_control(
                include_bytes!("../../assets/icons/time-mode.svg"),
                mode == Mode::Time,
                Mode::Time,
                opacity,
                enabled,
                scale
            ),
            mode_control(
                include_bytes!("../../assets/icons/word-mode.svg"),
                mode == Mode::Words,
                Mode::Words,
                opacity,
                enabled,
                scale
            ),
            opacity,
            10.,
            scale,
        ),
    ]
    .spacing(10. * scale);
    let controls = container(controls)
        .padding(iced::Padding::ZERO.top(30.))
        .center_x(Fill);
    let picker: Element<'static, Message> = match amount_picker.filter(|_| enabled) {
        Some(mode) => container(amount_bar(mode, scale))
            .padding(
                iced::Padding::ZERO
                    .top(30. + 35. * scale)
                    .left(if mode == Mode::Words {
                        120. * scale
                    } else {
                        60. * scale
                    }),
            )
            .center_x(Fill)
            .into(),
        None => Space::new().into(),
    };
    stack![controls, picker]
        .height(if enabled && amount_picker.is_some() {
            30. + 65. * scale
        } else {
            30. + 30. * scale
        })
        .into()
}

fn mode_control(
    bytes: &'static [u8],
    active: bool,
    mode: Mode,
    opacity: f32,
    enabled: bool,
    scale: f32,
) -> Element<'static, Message> {
    let control = control(
        bytes,
        active,
        enabled.then_some(Message::SelectMode(mode)),
        opacity,
        30.,
        scale,
    );
    if enabled {
        mouse_area(control)
            .on_right_press(Message::ToggleAmountPicker(mode))
            .into()
    } else {
        control
    }
}

fn amount_bar(mode: Mode, scale: f32) -> Element<'static, Message> {
    // Figma Words 103:10 / Times 7:65: 170 x 30, 8px corners,
    // 20px gaps between labels, with the final three-digit label wider.
    let choices = row(mode
        .amounts()
        .into_iter()
        .enumerate()
        .map(|(index, amount)| {
            button(
                container(
                    text(amount.to_string())
                        .font(theme::FONT)
                        .size(16. * scale)
                        .line_height(iced::widget::text::LineHeight::Absolute(
                            (20. * scale).into(),
                        )),
                )
                .center_x(if index == 3 { 49. * scale } else { 40. * scale })
                .center_y(30. * scale),
            )
            .padding(0)
            .on_press(Message::SelectAmount(mode, amount))
            .style(|_, status| button::Style {
                text_color: if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                    theme::palette().blue
                } else {
                    theme::palette().correct
                },
                ..Default::default()
            })
            .into()
        }));
    container(choices)
        .center_x(170. * scale)
        .height(30. * scale)
        .style(move |_| container::Style {
            background: Some(theme::palette().control_background.into()),
            border: iced::Border::default().rounded(8. * scale),
            ..Default::default()
        })
        .into()
}

fn label(
    value: &'static str,
    scale: f32,
) -> iced::widget::Text<'static, iced::Theme, iced::Renderer> {
    text(value)
        .font(Font::with_name("Google Sans Code"))
        .size(12. * scale)
        .line_height(iced::widget::text::LineHeight::Absolute(
            (15. * scale).into(),
        ))
}

fn connection(
    bytes: &'static [u8],
    name: &'static str,
    url: &'static str,
    opacity: f32,
    enabled: bool,
    scale: f32,
) -> Element<'static, Message> {
    button(
        row![
            icon(bytes, 20. * scale, 20. * scale)
                .opacity(opacity)
                .style(move |_, _| svg::Style {
                    color: Some(if name == "Github" {
                        theme::palette().correct
                    } else {
                        theme::palette().blue
                    })
                }),
            label(name, scale)
        ]
        .spacing(3. * scale)
        .align_y(iced::Center),
    )
    .padding(0)
    .on_press_maybe(enabled.then_some(Message::OpenConnection(url)))
    .style(move |_, status| button::Style {
        text_color: theme::alpha(
            if matches!(status, button::Status::Hovered) {
                theme::palette().blue
            } else {
                theme::palette().correct
            },
            opacity,
        ),
        ..Default::default()
    })
    .into()
}

pub fn footer(opacity: f32, enabled: bool, scale: f32) -> Element<'static, Message> {
    let links = row![
        connection(
            include_bytes!("../../assets/icons/github-logo.svg"),
            "Github",
            "https://github.com/Arik-Ahnaf/Typerr",
            opacity,
            enabled,
            scale
        ),
        connection(
            include_bytes!("../../assets/icons/twitter-logo.svg"),
            "Twitter",
            "https://x.com/ArikAhnaf1",
            opacity,
            enabled,
            scale
        ),
        connection(
            include_bytes!("../../assets/icons/discord-logo.svg"),
            "Discord",
            "https://discord.gg/FYehF2KCw4",
            opacity,
            enabled,
            scale
        ),
    ]
    .spacing(10. * scale);
    let version = row![
        icon(
            include_bytes!("../../assets/icons/fa-branch.svg"),
            20. * scale,
            20. * scale
        )
        .opacity(opacity)
        .style(|_, _| svg::Style {
            color: Some(theme::palette().orange)
        }),
        label(concat!("V", env!("CARGO_PKG_VERSION")), scale)
            .color(theme::alpha(theme::palette().correct, opacity))
    ]
    .spacing(2. * scale)
    .align_y(iced::Center);
    let palette = row![
        icon(
            include_bytes!("../../assets/icons/fa-pallet.svg"),
            20. * scale,
            20. * scale
        )
        .opacity(opacity)
        .style(|_, _| svg::Style {
            color: Some(theme::palette().orange)
        }),
        label(theme::palette().name, scale).color(theme::alpha(theme::palette().correct, opacity))
    ]
    .spacing(2. * scale)
    .align_y(iced::Center);
    container(row![links, Space::new().width(Fill), version, palette].spacing(8. * scale))
        .padding(
            iced::Padding::ZERO
                .left(18. * scale)
                .right(20. * scale)
                .bottom(20. * scale),
        )
        .width(Fill)
        .into()
}

/// Fit actual renderer-measured glyphs, including unusually large saved values.
pub(super) fn fitted_size(content: &str, font: Font, size: f32, width: f32) -> f32 {
    size * (width / measured_width(content, font, size).max(1.)).min(1.)
}

pub(super) fn measured_width(content: &str, font: Font, size: f32) -> f32 {
    type NativeParagraph = <Renderer as native_text::Renderer>::Paragraph;
    NativeParagraph::with_text(native_text::Text {
        content,
        bounds: Size::INFINITE,
        size: size.into(),
        line_height: native_text::LineHeight::Relative(1.25),
        font,
        align_x: native_text::Alignment::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: native_text::Shaping::Basic,
        wrapping: native_text::Wrapping::None,
    })
    .min_width()
}

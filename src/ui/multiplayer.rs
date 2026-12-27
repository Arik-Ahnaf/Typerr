//! Multiplayer modals from FigCraft: create-or-join (501), join (808) and the
//! lobby (655).
//! The status lines and the race strip are placeholders without a design yet.
//! `app/online.rs` supplies the lobby data.
use super::{chrome::fitted_size, theme};
use crate::app::Message;
use iced::{
    Border, Color, Element, Fill, Padding, Size,
    widget::{
        Space, button, column, container, hover, responsive, row, scrollable, stack, svg, text,
        text_input,
    },
};

const CHOICE_SIZE: Size = Size::new(500., 200.);
const JOIN_SIZE: Size = Size::new(500., 200.);
const LOBBY_SIZE: Size = Size::new(500., 300.);
/// Lobby codes are this many digits, like the design's sample.
const CODE_LENGTH: usize = 6;
pub const CODE_INPUT: &str = "lobby-code";
/// The design's stand-in for a player's profile picture.
const AVATAR: Color = Color::from_rgb8(0xD9, 0xD9, 0xD9);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Open,
    Close,
    Create,
    Join,
    /// Keyboard focus only: the lobby code field.
    EditCode,
    CopyCode,
    Start,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub name: String,
    /// `None` until the player has completed a test.
    pub average_wpm: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lobby {
    pub code: String,
    pub capacity: usize,
    pub players: Vec<Player>,
    /// Says what the lobby is waiting for.
    pub status: &'static str,
    /// Only the host can start, once somebody has joined.
    pub can_start: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Modal {
    Choice,
    /// The lobby code typed so far.
    Join(String),
    Lobby(Lobby),
}

impl Modal {
    /// Keyboard order.
    fn actions(&self) -> [Event; 3] {
        match self {
            Self::Choice => [Event::Create, Event::Join, Event::Close],
            Self::Join(_) => [Event::EditCode, Event::Join, Event::Close],
            Self::Lobby(_) => [Event::Start, Event::Close, Event::CopyCode],
        }
    }
}

/// Connection progress or a problem, shown on the choice and join modals.
#[derive(Debug, Clone, PartialEq)]
pub struct Notice {
    pub text: String,
    pub error: bool,
}

/// A racer's standing during a race.
#[derive(Debug, Clone, PartialEq)]
pub struct Standing {
    pub name: String,
    pub wpm: u32,
    pub local: bool,
}

#[derive(Debug, Default)]
pub struct State {
    pub modal: Option<Modal>,
    /// The last race in placement order, shown by the multiplayer score page.
    pub results: Vec<super::multiplayer_score::Racer>,
    pub notice: Option<Notice>,
    focus: Option<usize>,
}

impl State {
    pub fn show(&mut self, modal: Option<Modal>) {
        // The join modal opens ready to type the code.
        self.focus = matches!(modal, Some(Modal::Join(_))).then_some(0);
        self.modal = modal;
        self.notice = None;
    }

    /// Opens the lobby, or refreshes an open one without moving keyboard focus.
    pub fn show_lobby(&mut self, lobby: Lobby) {
        if let Some(Modal::Lobby(open)) = &mut self.modal {
            *open = lobby;
        } else {
            self.show(Some(Modal::Lobby(lobby)));
        }
    }

    pub fn notify(&mut self, text: impl Into<String>, error: bool) {
        self.notice = Some(Notice {
            text: text.into(),
            error,
        });
    }

    pub fn move_focus(&mut self, backwards: bool) {
        self.focus = Some(match (self.focus, backwards) {
            (None, false) => 0,
            (None, true) => 2,
            (Some(index), false) => (index + 1) % 3,
            (Some(index), true) => (index + 2) % 3,
        });
    }

    pub fn edit_code(&mut self, value: &str) {
        if let Some(Modal::Join(code)) = &mut self.modal {
            *code = value
                .chars()
                .filter(char::is_ascii_digit)
                .take(CODE_LENGTH)
                .collect();
            self.focus = Some(0);
        }
    }

    /// The typed lobby code once it is complete.
    pub fn complete_code(&self) -> Option<&str> {
        match &self.modal {
            Some(Modal::Join(code)) if code.len() == CODE_LENGTH => Some(code),
            _ => None,
        }
    }

    pub fn focused(&self) -> Option<Event> {
        Some(self.modal.as_ref()?.actions()[self.focus?])
    }
}

pub fn view<'a>(modal: &'a Modal, state: &'a State) -> Element<'a, Message> {
    responsive(move |size| {
        // Every preset leaves room for the 500 x 300 lobby inside its window.
        let scale = super::sizing::Preset::for_window(size).scale();
        let (size, contents) = match modal {
            Modal::Choice => (
                CHOICE_SIZE,
                stack![
                    choice(state.focused(), scale),
                    notice(state.notice.as_ref(), scale)
                ]
                .into(),
            ),
            Modal::Join(code) => (
                JOIN_SIZE,
                stack![
                    join(code, state.focused(), scale),
                    notice(state.notice.as_ref(), scale)
                ]
                .into(),
            ),
            Modal::Lobby(lobby) => (LOBBY_SIZE, lobby_view(lobby, state.focused(), scale)),
        };
        let card = container(contents)
            .width(size.width * scale)
            .height(size.height * scale)
            .style(move |_| container::Style {
                background: Some(theme::palette().background.into()),
                border: Border::default().rounded(16. * scale),
                text_color: Some(theme::palette().correct),
                ..Default::default()
            });
        container(card)
            .center_x(Fill)
            .center_y(Fill)
            .style(|_| container::Style {
                background: Some(Color::from_rgba(0., 0., 0., 0.6).into()),
                ..Default::default()
            })
            .into()
    })
    .into()
}

fn at<'a>(
    content: impl Into<Element<'a, Message>>,
    x: f32,
    y: f32,
    scale: f32,
) -> Element<'a, Message> {
    container(content)
        .padding(Padding::ZERO.left(x * scale).top(y * scale))
        .into()
}

fn action(
    label: &'static str,
    event: Event,
    focused: Option<Event>,
    fill: Color,
    [height, font_size, radius]: [f32; 3],
    scale: f32,
) -> Element<'static, Message> {
    button(
        text(label)
            .font(theme::PROPORTIONAL_SEMIBOLD_FONT)
            .size(font_size * scale)
            .line_height(1.25)
            .width(Fill)
            .height(Fill)
            .center(),
    )
    .width(100. * scale)
    .height(height * scale)
    .padding(0)
    .on_press(Message::Multiplayer(event))
    .style(move |_, status| button::Style {
        background: Some(fill.into()),
        text_color: Color::WHITE,
        border: Border {
            radius: (radius * scale).into(),
            width: outline(focused == Some(event), status, scale),
            color: theme::palette().correct,
        },
        ..Default::default()
    })
    .into()
}

fn icon_button(
    bytes: &'static [u8],
    event: Event,
    focused: Option<Event>,
    scale: f32,
) -> Element<'static, Message> {
    button(
        svg(svg::Handle::from_memory(bytes))
            .width(24. * scale)
            .height(24. * scale)
            .style(|_, status| svg::Style {
                color: Some(if status == svg::Status::Hovered {
                    theme::palette().pending
                } else {
                    theme::palette().correct
                }),
            }),
    )
    .padding(0)
    .on_press(Message::Multiplayer(event))
    .style(move |_, _| button::Style {
        border: Border {
            radius: (12. * scale).into(),
            width: if focused == Some(event) { scale } else { 0. },
            color: theme::palette().blue,
        },
        ..Default::default()
    })
    .into()
}

fn outline(focused: bool, status: button::Status, scale: f32) -> f32 {
    if focused || matches!(status, button::Status::Hovered | button::Status::Pressed) {
        scale
    } else {
        0.
    }
}

/// A centered line of small text, `top` below the card's edge.
fn status_line(content: &str, color: Color, top: f32, scale: f32) -> Element<'_, Message> {
    container(
        text(content)
            .font(theme::PROPORTIONAL_FONT)
            .size(12. * scale)
            .line_height(1.25)
            .color(color),
    )
    .padding(Padding::ZERO.top(top * scale))
    .center_x(Fill)
    .into()
}

fn notice(notice: Option<&Notice>, scale: f32) -> Element<'_, Message> {
    let Some(notice) = notice else {
        return Space::new().into();
    };
    let color = if notice.error {
        theme::palette().incorrect
    } else {
        theme::palette().pending
    };
    status_line(&notice.text, color, 179., scale)
}

/// The countdown, then the racers from first to last, between text and footer.
pub fn race_strip<'a>(
    countdown: Option<u64>,
    standings: Vec<Standing>,
    scale: f32,
) -> Element<'a, Message> {
    let label = |value: String, color| {
        text(value)
            .font(theme::PROPORTIONAL_FONT)
            .size(12. * scale)
            .line_height(1.25)
            .color(color)
    };
    let palette = theme::palette();
    let contents: Element<'a, Message> = match countdown {
        Some(seconds) => label(format!("Race starts in {seconds}"), palette.orange).into(),
        None => row(standings.into_iter().enumerate().map(|(index, racer)| {
            let color = if racer.local {
                palette.correct
            } else {
                palette.pending
            };
            let text = format!("{}. {} {} wpm", index + 1, racer.name, racer.wpm);
            label(text, color).into()
        }))
        .spacing(16. * scale)
        .wrap()
        .into(),
    };
    container(container(contents).max_width(600. * scale))
        .padding(Padding::ZERO.bottom(50. * scale))
        .center_x(Fill)
        .align_bottom(Fill)
        .into()
}

fn choice(focused: Option<Event>, scale: f32) -> Element<'static, Message> {
    const BUTTON: [f32; 3] = [45., 20., 16.];
    stack![
        container(
            text("Create or join a multiplayer lobby")
                .font(theme::PROPORTIONAL_BOLD_FONT)
                .size(24. * scale)
                .line_height(1.25)
        )
        .padding(Padding::ZERO.top(47.5 * scale))
        .center_x(Fill),
        at(
            row![
                action(
                    "Create",
                    Event::Create,
                    focused,
                    theme::palette().purple,
                    BUTTON,
                    scale
                ),
                action(
                    "Join",
                    Event::Join,
                    focused,
                    theme::palette().sky,
                    BUTTON,
                    scale
                ),
            ]
            .spacing(20. * scale),
            141.,
            108.,
            scale,
        ),
        at(
            icon_button(
                include_bytes!("../../assets/icons/close.svg"),
                Event::Close,
                focused,
                scale
            ),
            456.,
            20.,
            scale,
        ),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn join<'a>(code: &'a str, focused: Option<Event>, scale: f32) -> Element<'a, Message> {
    const BUTTON: [f32; 3] = [45., 20., 16.];
    let field = text_input("Type here...", code)
        .id(CODE_INPUT)
        .on_input(Message::LobbyCode)
        .font(if code.is_empty() {
            theme::ITALIC_FONT
        } else {
            theme::FONT
        })
        .size(16. * scale)
        .line_height(1.25)
        .padding([12.5 * scale, 16. * scale])
        .width(420. * scale)
        .style(move |_, _| text_input::Style {
            background: theme::palette().control_background.into(),
            border: Border::default().rounded(12. * scale),
            icon: theme::palette().pending,
            placeholder: theme::palette().pending,
            value: theme::palette().correct,
            selection: theme::palette().pending,
        });
    stack![
        at(
            text("Type lobby code")
                .font(theme::PROPORTIONAL_BOLD_FONT)
                .size(24. * scale)
                .line_height(1.25),
            40.,
            26.,
            scale,
        ),
        at(field, 40., 64., scale),
        at(
            row![
                action(
                    "Join",
                    Event::Join,
                    focused,
                    theme::palette().sky,
                    BUTTON,
                    scale
                ),
                action(
                    "Cancel",
                    Event::Close,
                    focused,
                    theme::palette().control_background,
                    BUTTON,
                    scale
                ),
            ]
            .spacing(20. * scale),
            140.,
            129.,
            scale,
        ),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn lobby_view(lobby: &Lobby, focused: Option<Event>, scale: f32) -> Element<'_, Message> {
    const BUTTON: [f32; 3] = [32., 16., 12.];
    let bar = |width: iced::Length, height: f32, color: Color| {
        container(Space::new())
            .width(width)
            .height(height * scale)
            .style(move |_| container::Style {
                background: Some(color.into()),
                ..Default::default()
            })
    };
    // The underline follows the measured width of the title.
    let title = column![
        text(format!("Your lobby code is: {}", lobby.code))
            .font(theme::PROPORTIONAL_BOLD_FONT)
            .size(24. * scale)
            .line_height(1.25),
        bar(Fill, 4., theme::palette().orange),
    ]
    .spacing(2. * scale)
    .width(iced::Length::Shrink);
    let copy = container(icon_button(
        include_bytes!("../../assets/icons/copy.svg"),
        Event::CopyCode,
        focused,
        scale,
    ))
    .padding(Padding::ZERO.top(3. * scale));
    let count = container(
        text(format!("{}/{}", lobby.players.len(), lobby.capacity))
            .font(theme::PROPORTIONAL_FONT)
            .size(16. * scale)
            .line_height(1.25),
    )
    .padding(Padding::ZERO.top(25. * scale).right(30. * scale))
    .align_right(Fill);
    let players = scrollable(column(
        lobby.players.iter().map(|player| player_row(player, scale)),
    ))
    .direction(scrollbar(scale))
    .width(456. * scale)
    .height(120. * scale)
    .style(scrollbar_style(scale));
    stack![
        at(row![title, copy].spacing(8. * scale), 20., 20., scale),
        count,
        at(players, 30., 70., scale),
        status_line(lobby.status, theme::palette().pending, 212., scale),
        at(bar(Fill, 1., theme::palette().correct), 0., 249.5, scale),
        at(
            row![
                action(
                    "Start",
                    Event::Start,
                    focused,
                    theme::alpha(
                        theme::palette().purple,
                        if lobby.can_start { 1. } else { 0.4 }
                    ),
                    BUTTON,
                    scale
                ),
                action(
                    "Cancel",
                    Event::Close,
                    focused,
                    theme::palette().control_background,
                    BUTTON,
                    scale
                ),
            ]
            .spacing(20. * scale),
            140.,
            259.,
            scale,
        ),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

pub(super) fn scrollbar(scale: f32) -> scrollable::Direction {
    scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(6. * scale)
            .scroller_width(6. * scale)
            .spacing(10. * scale),
    )
}

pub(super) fn scrollbar_style(
    scale: f32,
) -> impl Fn(&iced::Theme, scrollable::Status) -> scrollable::Style {
    move |theme, status| {
        let mut style = scrollable::default(theme, status);
        let border = Border::default().rounded(3. * scale);
        style.vertical_rail.background = Some(theme::palette().control_background.into());
        style.vertical_rail.border = border;
        style.vertical_rail.scroller.background = theme::palette().pending.into();
        style.vertical_rail.scroller.border = border;
        style
    }
}

pub(super) fn placeholder_avatar(diameter: f32) -> Element<'static, Message> {
    container(Space::new())
        .width(diameter)
        .height(diameter)
        .style(move |_| container::Style {
            background: Some(AVATAR.into()),
            border: Border::default().rounded(diameter / 2.),
            ..Default::default()
        })
        .into()
}

fn player_row(player: &Player, scale: f32) -> Element<'_, Message> {
    let contents = move |highlighted: bool| {
        let label = |value: String, size: f32| {
            text(value)
                .font(theme::PROPORTIONAL_MEDIUM_FONT)
                .size(size)
                .line_height(1.25)
                .wrapping(text::Wrapping::None)
        };
        let name_size = fitted_size(
            &player.name,
            theme::PROPORTIONAL_MEDIUM_FONT,
            20. * scale,
            224. * scale,
        );
        container(
            row![
                placeholder_avatar(30. * scale),
                label(player.name.clone(), name_size),
                Space::new().width(Fill),
                label(
                    player
                        .average_wpm
                        .map_or("Avg. Wpm: N/A".into(), |wpm| format!("Avg. Wpm: {wpm}")),
                    20. * scale
                ),
            ]
            .spacing(10. * scale)
            .align_y(iced::Center),
        )
        .padding([0., 10. * scale])
        .width(440. * scale)
        .center_y(40. * scale)
        .style(move |_| container::Style {
            background: highlighted.then_some(theme::palette().control_background.into()),
            border: Border::default().rounded(4. * scale),
            ..Default::default()
        })
    };
    hover(contents(false), contents(true))
}

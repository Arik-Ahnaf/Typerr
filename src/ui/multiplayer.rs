//! Multiplayer modals from FigCraft: create-or-join (501), join (808),
//! connecting (1098), failed (1483) and the lobby (655), plus the host's buttons
//! on the race page (1294, 1297). The name warning has no design; it follows the
//! failed modal. Guests see the host's lobby with a hint in place of its buttons,
//! and its race settings (1698) without the controls.
//! `app/online.rs` supplies the lobby data.
use super::{chrome::fitted_size, theme};
use crate::app::Message;
use iced::{
    Border, Color, Element, Fill, Font, Padding, Radians, Rectangle, Renderer, Size, Theme, mouse,
    widget::{
        Space, button, canvas, column, container, hover, responsive, row, scrollable, stack, svg,
        text, text_input,
    },
    window,
};
use std::time::Instant;
use typerr::{
    multiplayer::{Course, Request, limits},
    storage::TestMode,
};

const CHOICE_SIZE: Size = Size::new(500., 200.);
const JOIN_SIZE: Size = Size::new(500., 200.);
const CONNECTION_SIZE: Size = Size::new(500., 200.);
const LOBBY_SIZE: Size = Size::new(500., 300.);
/// Lobby codes are this many digits, like the design's sample.
const CODE_LENGTH: usize = 6;
pub const CODE_INPUT: &str = "lobby-code";
pub const AMOUNT_INPUT: &str = "race-amount";
/// Enough for the longest race of either mode.
const AMOUNT_LENGTH: usize = 3;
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
    /// The host's choice between a timed race and a number of words.
    RaceType(TestMode),
    /// Keyboard focus only: the race's length.
    EditAmount,
    /// Accepts the name that multiplayer can show.
    Continue,
    /// Returns from a failure to the step that led to it.
    Retry,
    /// Closes the lobby modal and gathers everyone on the race page.
    Start,
    /// Begins the race.
    Play,
    /// Ends the lobby for everyone.
    Disband,
    Leave,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    pub name: String,
    /// `None` until the player has completed a test.
    pub average_wpm: Option<u32>,
}

/// The race settings as the host edits them, so an amount may be unfinished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaceSettings {
    pub mode: TestMode,
    pub amount: String,
}

impl RaceSettings {
    pub fn new(mode: TestMode, amount: u16) -> Self {
        Self {
            mode,
            amount: amount.to_string(),
        }
    }

    pub fn edit_amount(&mut self, value: &str) {
        self.amount = value
            .chars()
            .filter(char::is_ascii_digit)
            .skip_while(|digit| *digit == '0')
            .take(AMOUNT_LENGTH)
            .collect();
    }

    /// The amount, if a race can have it.
    pub fn valid_amount(&self) -> Option<u16> {
        let (min, max) = limits(self.mode);
        let amount = self.amount.parse().ok()?;
        (min..=max).contains(&amount).then_some(amount)
    }
}

impl From<Course> for RaceSettings {
    fn from(course: Course) -> Self {
        Self::new(course.mode, course.amount)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lobby {
    pub code: String,
    pub capacity: usize,
    pub players: Vec<Player>,
    /// `None` for guests of a host whose settings are unknown.
    pub settings: Option<RaceSettings>,
    /// The local player is the host; only they get Start and Cancel, and can
    /// change the settings.
    pub hosting: bool,
    /// Somebody else has joined, so a race is possible.
    pub has_company: bool,
}

impl Lobby {
    pub fn can_start(&self) -> bool {
        self.hosting && self.has_company && self.valid_settings()
    }

    pub fn valid_settings(&self) -> bool {
        self.settings
            .as_ref()
            .is_some_and(|settings| settings.valid_amount().is_some())
    }
}

/// Why there is no lobby, or no longer one.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub title: &'static str,
    pub reason: String,
    /// `None` when trying again is pointless.
    pub retry: Option<Request>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Modal {
    Choice,
    /// The lobby code typed so far.
    Join(String),
    /// Warns that the player's name loses some characters, and holds what is left.
    Renamed(Request, String),
    Connecting(Request),
    Failed(Failure),
    /// The host closes this with Start; for guests it stays until the race starts.
    Lobby(Lobby),
}

impl Modal {
    /// Keyboard order.
    fn actions(&self) -> &'static [Event] {
        match self {
            Self::Choice => &[Event::Create, Event::Join, Event::Close],
            Self::Join(_) => &[Event::EditCode, Event::Join, Event::Close],
            Self::Renamed(..) => &[Event::Continue, Event::Close],
            Self::Failed(Failure { retry: Some(_), .. }) => &[Event::Retry, Event::Close],
            Self::Connecting(_) | Self::Failed(_) => &[Event::Close],
            Self::Lobby(Lobby { hosting: false, .. }) => &[Event::CopyCode],
            Self::Lobby(_) => &[
                Event::RaceType(TestMode::Time),
                Event::RaceType(TestMode::Words),
                Event::EditAmount,
                Event::Start,
                Event::Close,
                Event::CopyCode,
            ],
        }
    }
}

#[derive(Debug, Default)]
pub struct State {
    pub modal: Option<Modal>,
    /// The last race in placement order, shown by the multiplayer score page.
    pub results: Vec<super::multiplayer_score::Racer>,
    /// Why the lobby ended while its results are still on screen.
    pub ended: Option<String>,
    focus: Option<usize>,
}

impl State {
    pub fn show(&mut self, modal: Option<Modal>) {
        // The join modal opens ready to type the code.
        self.focus = matches!(modal, Some(Modal::Join(_))).then_some(0);
        self.modal = modal;
    }

    /// Opens the lobby, or refreshes an open one without moving keyboard focus.
    /// A guest who becomes the host gets other buttons, so their focus is dropped.
    pub fn show_lobby(&mut self, lobby: Lobby) {
        match &mut self.modal {
            Some(Modal::Lobby(open)) if open.hosting == lobby.hosting => *open = lobby,
            _ => self.show(Some(Modal::Lobby(lobby))),
        }
    }

    pub fn move_focus(&mut self, backwards: bool) {
        let Some(modal) = &self.modal else { return };
        let count = modal.actions().len();
        self.focus = Some(match (self.focus, backwards) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(index), false) => (index + 1) % count,
            (Some(index), true) => (index + count - 1) % count,
        });
    }

    pub fn focus(&mut self, event: Event) {
        let actions = self.modal.as_ref().map_or(&[][..], Modal::actions);
        self.focus = actions.iter().position(|action| *action == event);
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
            Modal::Choice => (CHOICE_SIZE, choice(state.focused(), scale)),
            Modal::Join(code) => (JOIN_SIZE, join(code, state.focused(), scale)),
            Modal::Renamed(_, name) => (CONNECTION_SIZE, renamed(name, state.focused(), scale)),
            Modal::Connecting(request) => {
                (CONNECTION_SIZE, connecting(request, state.focused(), scale))
            }
            Modal::Failed(failure) => (CONNECTION_SIZE, failed(failure, state.focused(), scale)),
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

/// Width, height, font size and corner radius of a labelled button.
pub(super) type Shape = [f32; 4];

pub(super) fn action(
    label: &'static str,
    event: Event,
    focused: Option<Event>,
    fill: Color,
    [width, height, font_size, radius]: Shape,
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
    .width(width * scale)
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

/// Content centered across the card, `top` below its edge.
fn centered<'a>(
    content: impl Into<Element<'a, Message>>,
    top: f32,
    scale: f32,
) -> Element<'a, Message> {
    container(content)
        .padding(Padding::ZERO.top(top * scale))
        .center_x(Fill)
        .into()
}

/// The title and message of the connecting and failed modals.
fn message<'a>(title: &'a str, detail: String, top: f32, scale: f32) -> Element<'a, Message> {
    let line = |value: String, font: Font, size: f32| {
        let size = fitted_size(&value, font, size * scale, 460. * scale);
        text(value)
            .font(font)
            .size(size)
            .line_height(1.25)
            .wrapping(text::Wrapping::None)
    };
    stack![
        centered(
            line(title.into(), theme::PROPORTIONAL_BOLD_FONT, 24.).color(Color::WHITE),
            top,
            scale
        ),
        centered(
            line(detail, theme::PROPORTIONAL_MEDIUM_FONT, 16.),
            top + 33.,
            scale
        ),
    ]
    .into()
}

fn connecting(request: &Request, focused: Option<Event>, scale: f32) -> Element<'_, Message> {
    let (title, detail) = match request {
        Request::Create => ("Creating lobby...", "You will get a code to share".into()),
        Request::Join(code) => ("Joining lobby...", format!("Lobby code: {code}")),
    };
    let spinner = canvas(Spinner { scale })
        .width(36. * scale)
        .height(36. * scale);
    stack![
        centered(spinner, 20., scale),
        message(title, detail, 64., scale),
        centered(
            action(
                "Cancel",
                Event::Close,
                focused,
                theme::palette().control_background,
                [100., 45., 20., 16.],
                scale
            ),
            133.,
            scale
        ),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn warning_icon(color: Color, scale: f32) -> Element<'static, Message> {
    svg(svg::Handle::from_memory(include_bytes!(
        "../../assets/icons/failed.svg"
    )))
    .width(40. * scale)
    .height(40. * scale)
    .style(move |_, _| svg::Style { color: Some(color) })
    .into()
}

fn renamed(name: &str, focused: Option<Event>, scale: f32) -> Element<'_, Message> {
    const BUTTON: Shape = [120., 45., 20., 16.];
    let palette = theme::palette();
    let buttons = row![
        action(
            "Continue",
            Event::Continue,
            focused,
            palette.sky,
            BUTTON,
            scale
        ),
        action(
            "Cancel",
            Event::Close,
            focused,
            palette.control_background,
            BUTTON,
            scale
        ),
    ];
    stack![
        centered(warning_icon(palette.yellow, scale), 18., scale),
        message(
            "Some characters in your name can't be used",
            format!("You will be \"{name}\" in this lobby. Your saved name stays the same."),
            62.,
            scale
        ),
        centered(buttons.spacing(20. * scale), 133., scale),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

fn failed(failure: &Failure, focused: Option<Event>, scale: f32) -> Element<'_, Message> {
    const BUTTON: Shape = [120., 45., 20., 16.];
    let retry = failure.retry.as_ref().map(|_| {
        action(
            "Try again",
            Event::Retry,
            focused,
            theme::palette().sky,
            BUTTON,
            scale,
        )
    });
    let close = action(
        if retry.is_some() { "Cancel" } else { "Close" },
        Event::Close,
        focused,
        theme::palette().control_background,
        BUTTON,
        scale,
    );
    stack![
        centered(warning_icon(theme::palette().incorrect, scale), 18., scale),
        message(failure.title, failure.reason.clone(), 62., scale),
        centered(row![retry, close].spacing(20. * scale), 133., scale),
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

/// A quarter arc turning once a second. It requests its own redraws, so nothing
/// animates once the modal is gone.
struct Spinner {
    scale: f32,
}

impl canvas::Program<Message> for Spinner {
    /// When it first appeared, and the current frame.
    type State = Option<(Instant, Instant)>;

    fn update(
        &self,
        state: &mut Self::State,
        event: &iced::Event,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let iced::Event::Window(window::Event::RedrawRequested(now)) = event else {
            return None;
        };
        state.get_or_insert((*now, *now)).1 = *now;
        Some(canvas::Action::request_redraw())
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        use std::f32::consts::{FRAC_PI_2, TAU};
        let turn = state.map_or(0., |(start, now)| (now - start).as_secs_f32().fract() * TAU);
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let (center, radius) = (frame.center(), 16. * self.scale);
        let stroke = |color| {
            canvas::Stroke::default()
                .with_color(color)
                .with_width(4. * self.scale)
                .with_line_cap(canvas::LineCap::Round)
        };
        let palette = theme::palette();
        let track = canvas::Path::circle(center, radius);
        frame.stroke(&track, stroke(palette.control_background));
        let arc = canvas::Path::new(|path| {
            path.arc(canvas::path::Arc {
                center,
                radius,
                start_angle: Radians(turn - FRAC_PI_2),
                end_angle: Radians(turn),
            });
        });
        frame.stroke(&arc, stroke(palette.blue));
        vec![frame.into_geometry()]
    }
}

/// Play and Disband, below the race page's text. The caller places them.
pub fn host_buttons(can_play: bool, scale: f32) -> Element<'static, Message> {
    let control = |artwork: &'static [u8], size: f32, event, fill: Color| {
        button(
            container(
                svg(svg::Handle::from_memory(artwork))
                    .width(size * scale)
                    .height(size * scale)
                    .style(|_, _| svg::Style {
                        color: Some(Color::WHITE),
                    }),
            )
            .center(Fill),
        )
        .width(100. * scale)
        .height(45. * scale)
        .padding(0)
        .on_press(Message::Multiplayer(event))
        .style(move |_, status| button::Style {
            background: Some(fill.into()),
            border: Border {
                radius: (16. * scale).into(),
                width: outline(false, status, scale),
                color: theme::palette().correct,
            },
            ..Default::default()
        })
    };
    row![
        control(
            include_bytes!("../../assets/icons/play.svg"),
            24.,
            Event::Play,
            available(theme::palette().purple, can_play),
        ),
        control(
            include_bytes!("../../assets/icons/disband.svg"),
            28.,
            Event::Disband,
            theme::palette().incorrect,
        ),
    ]
    .spacing(20. * scale)
    .into()
}

/// Dims a button that cannot be used yet.
pub(super) fn available(fill: Color, available: bool) -> Color {
    theme::alpha(fill, if available { 1. } else { 0.4 })
}

fn choice(focused: Option<Event>, scale: f32) -> Element<'static, Message> {
    const BUTTON: Shape = [100., 45., 20., 16.];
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
    const BUTTON: Shape = [100., 45., 20., 16.];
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
    const BUTTON: Shape = [100., 32., 16., 12.];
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
    let controls = if lobby.hosting {
        at(
            row![
                action(
                    "Start",
                    Event::Start,
                    focused,
                    available(theme::palette().purple, lobby.can_start()),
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
        )
    } else {
        centered(
            text("Waiting for the host to start. Press Esc to leave.")
                .font(theme::PROPORTIONAL_MEDIUM_FONT)
                .size(16. * scale)
                .line_height(1.25)
                .color(theme::palette().pending),
            265.,
            scale,
        )
    };
    stack![
        at(row![title, copy].spacing(8. * scale), 20., 20., scale),
        count,
        at(players, 30., 70., scale),
        lobby.settings.as_ref().map(|settings| stack![
            at(bar(Fill, 1., theme::palette().correct), 0., 199.5, scale),
            race_settings(settings, lobby.hosting, focused, scale),
        ]
        .width(Fill)
        .height(Fill)),
        at(bar(Fill, 1., theme::palette().correct), 0., 249.5, scale),
        controls,
    ]
    .width(Fill)
    .height(Fill)
    .into()
}

/// The host's controls, or the same row to read for guests.
fn race_settings(
    settings: &RaceSettings,
    editable: bool,
    focused: Option<Event>,
    scale: f32,
) -> Element<'_, Message> {
    const TOP: f32 = 209.;
    let palette = theme::palette();
    let valid = !editable || settings.valid_amount().is_some();
    let rounded = move |fill: Color| container::Style {
        background: Some(fill.into()),
        border: Border::default().rounded(12. * scale),
        ..Default::default()
    };
    let label = |value, x| {
        let label = text(value)
            .font(theme::PROPORTIONAL_MEDIUM_FONT)
            .size(16. * scale)
            .line_height(1.25);
        at(label, x, TOP + 6., scale)
    };
    let option = |value, mode| -> Element<'_, Message> {
        let fill = if settings.mode == mode {
            palette.pending
        } else {
            Color::TRANSPARENT
        };
        if editable {
            let shape = [70., 32., 16., 12.];
            return action(value, Event::RaceType(mode), focused, fill, shape, scale);
        }
        let value = text(value)
            .font(theme::PROPORTIONAL_SEMIBOLD_FONT)
            .size(16. * scale)
            .line_height(1.25)
            .color(Color::WHITE);
        container(value)
            .center_x(70. * scale)
            .center_y(32. * scale)
            .style(move |_| rounded(fill))
            .into()
    };
    let types = container(row![
        option("Time", TestMode::Time),
        option("Words", TestMode::Words)
    ])
    .style(move |_| rounded(palette.control_background));
    let amount: Element<'_, Message> = if editable {
        text_input("", &settings.amount)
            .id(AMOUNT_INPUT)
            .on_input(Message::RaceAmount)
            .font(theme::PROPORTIONAL_MEDIUM_FONT)
            .size(16. * scale)
            .line_height(1.25)
            .align_x(iced::Center)
            .padding([6. * scale, 8. * scale])
            .width(60. * scale)
            .style(move |_, status| {
                let active = matches!(
                    status,
                    text_input::Status::Focused { .. } | text_input::Status::Hovered
                );
                text_input::Style {
                    background: palette.control_background.into(),
                    border: Border {
                        radius: (12. * scale).into(),
                        width: if active || !valid { scale } else { 0. },
                        color: if valid {
                            palette.correct
                        } else {
                            palette.incorrect
                        },
                    },
                    icon: palette.pending,
                    placeholder: palette.pending,
                    value: Color::WHITE,
                    selection: palette.pending,
                }
            })
            .into()
    } else {
        let value = text(&settings.amount)
            .font(theme::PROPORTIONAL_MEDIUM_FONT)
            .size(16. * scale)
            .line_height(1.25)
            .color(Color::WHITE);
        container(value)
            .center_x(60. * scale)
            .center_y(32. * scale)
            .style(move |_| rounded(palette.control_background))
            .into()
    };
    let (min, max) = limits(settings.mode);
    let hint = match settings.mode {
        TestMode::Time if valid => format!("Max {max}"),
        _ => format!("{min} to {max}"),
    };
    let hint = text(hint)
        .font(theme::PROPORTIONAL_FONT)
        .size(12. * scale)
        .line_height(1.25)
        .color(if valid {
            theme::alpha(palette.correct, 0.7)
        } else {
            palette.incorrect
        });
    stack![
        label("Race type", 20.),
        at(types, 112., TOP, scale),
        label(
            match settings.mode {
                TestMode::Time => "Seconds",
                TestMode::Words => "Words",
            },
            272.
        ),
        at(amount, 352., TOP, scale),
        at(hint, 422., TOP + 8., scale),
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

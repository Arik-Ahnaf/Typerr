//! Match-Updater from FigCraft (1202): one line about the lobby or race in the
//! page header. `app/online.rs` decides what it says.
use super::{
    chrome::{lobby_header_room, measured_width},
    theme,
};
use crate::app::Message;
use iced::{
    Border, Color, Element, Fill, Padding, Size,
    widget::{container, row, text},
};

const FONT_SIZE: f32 = 16.;
const CHIP_PADDING: f32 = 10.;
const GAP: f32 = 6.;

#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    /// Shown in the Username-Chip. A message about nobody has no chip.
    pub name: Option<String>,
    pub status: String,
}

impl Update {
    pub fn plain(status: impl Into<String>) -> Self {
        Self {
            name: None,
            status: status.into(),
        }
    }

    pub fn about(name: impl Into<String>, status: impl Into<String>) -> Self {
        Self {
            name: Some(name.into()),
            status: status.into(),
        }
    }

    /// Width at scale 1.
    fn width(&self) -> f32 {
        let measure = |value| measured_width(value, theme::PROPORTIONAL_SEMIBOLD_FONT, FONT_SIZE);
        let chip = self
            .name
            .as_deref()
            .map_or(0., |name| measure(name) + 2. * CHIP_PADDING + GAP);
        chip + measure(&self.status)
    }
}

/// `score` places the line like the score pages' shorter header. It shrinks rather than
/// touching the branding or the account controls.
pub fn view(
    update: Update,
    user_name: &str,
    score: bool,
    size: Size,
    scale: f32,
) -> Element<'static, Message> {
    let height = if score { 20. } else { 30. } * scale;
    let room = lobby_header_room(user_name, score, size.width, scale);
    let scale = scale.min(room / update.width().max(1.));
    let label = move |value: String, color: Color| {
        text(value)
            .font(theme::PROPORTIONAL_SEMIBOLD_FONT)
            .size(FONT_SIZE * scale)
            .line_height(1.25)
            .wrapping(text::Wrapping::None)
            .color(color)
    };
    let palette = theme::palette();
    let chip = update.name.map(|name| {
        container(label(name, palette.background))
            .padding([0., CHIP_PADDING * scale])
            .center_y(25. * scale)
            .style(move |_| container::Style {
                background: Some(theme::palette().pending.into()),
                border: Border::default().rounded(8. * scale),
                ..Default::default()
            })
    });
    let line = row![chip, label(update.status, palette.pending)]
        .spacing(GAP * scale)
        .align_y(iced::Center);
    container(container(line).center_y(height))
        .padding(Padding::ZERO.top(30))
        .center_x(Fill)
        .into()
}

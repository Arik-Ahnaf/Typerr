//! Online lobbies and races: connects the multiplayer worker to the pages.
//!
//! A race is an ordinary test with a shared text and start time. Typing stays
//! local; the server only relays positions and collects the results.
use super::{App, Message, Page};
use crate::{
    settings::{Course, Mode},
    ui::{
        multiplayer::{Lobby, Modal, Player, Standing},
        multiplayer_score::Racer,
    },
};
use iced::{Element, Event, keyboard, widget::Space};
use std::{
    collections::BTreeMap,
    sync::mpsc::TryRecvError,
    time::{Duration, Instant},
};
use typerr::{
    multiplayer::{self, ClientMessage, Connection, Request, ServerMessage},
    storage::{ScoreWriter, TestMode},
    words,
};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(500);

pub(super) struct Online {
    pub connection: Connection,
    /// The latest snapshot; `None` while still connecting.
    pub lobby: Option<multiplayer::Lobby>,
    pub race: Option<Race>,
}

pub(super) struct Race {
    start: Instant,
    /// The local player's own choices, restored after the host's course.
    own_course: Course,
    /// Latest position and speed of the other racers.
    progress: BTreeMap<u32, (usize, u32)>,
    reported_at: Instant,
    reported_position: usize,
}

impl App {
    pub(super) fn racing(&self) -> bool {
        self.race().is_some()
    }

    fn race(&self) -> Option<&Race> {
        self.online.as_ref()?.race.as_ref()
    }

    /// The course to remember, which a race must not overwrite.
    pub(super) fn own_course(&self) -> Course {
        self.race()
            .map_or_else(|| self.main.course(), |race| race.own_course)
    }

    pub(super) fn connect(&mut self, request: Request) {
        let Some(server) = self.multiplayer_server.clone() else {
            self.multiplayer
                .notify("Multiplayer is not available yet.", true);
            return;
        };
        let history = self.score_writer.as_ref().map(ScoreWriter::dashboard);
        let average = move || {
            let data = history?.recv_timeout(Duration::from_secs(2)).ok()?.ok()?;
            Some(data.summary.average_wpm?.round().clamp(0., 999.) as u32)
        };
        let name = self.user_name().to_owned();
        self.multiplayer.notify("Connecting...", false);
        self.online = Some(Online {
            connection: Connection::open(server, request, name, average),
            lobby: None,
            race: None,
        });
    }

    /// Dropping the connection tells the server. A running race is abandoned.
    pub(super) fn leave_lobby(&mut self) {
        if let Some(race) = self.online.take().and_then(|online| online.race) {
            self.main.set_course(race.own_course);
            self.main.restart();
        }
    }

    pub(super) fn return_to_lobby(&mut self) {
        self.main.restart();
        self.page = Page::Typing;
        self.show_lobby();
    }

    fn show_lobby(&mut self) {
        if let Some(lobby) = self.online.as_ref().and_then(|o| o.lobby.as_ref()) {
            self.multiplayer.show_lobby(lobby_view(lobby));
        }
    }

    pub(super) fn request_race(&mut self) {
        let course = self.main.course();
        let (mode, amount) = match course.mode {
            Mode::Words => (TestMode::Words, course.word_target),
            Mode::Time => (TestMode::Time, course.time_limit_seconds),
        };
        self.send(ClientMessage::Start {
            course: multiplayer::Course {
                mode,
                amount,
                punctuation: course.options.punctuation,
                numbers: course.options.numbers,
            },
            text: words::generate(&mut rand::rng(), course.options),
        });
    }

    fn send(&self, message: ClientMessage) {
        if let Some(online) = &self.online {
            // A finished worker has already queued the reason as its last event.
            let _ = online.connection.commands.send(message);
        }
    }

    pub(super) fn poll_online(&mut self, now: Instant) {
        while let Some(online) = &self.online {
            match online.connection.events.try_recv() {
                Ok(multiplayer::Event::Message { message, received }) => {
                    self.receive(message, received);
                }
                Ok(multiplayer::Event::Closed(reason)) => self.disconnected(&reason),
                Err(TryRecvError::Disconnected) => self.disconnected(multiplayer::LOST),
                Err(TryRecvError::Empty) => break,
            }
        }
        self.report_progress(now);
    }

    fn receive(&mut self, message: ServerMessage, received: Instant) {
        let Some(online) = &mut self.online else {
            return;
        };
        match message {
            ServerMessage::Lobby(lobby) => {
                online.lobby = Some(lobby);
                // During a race and on its score page the lobby stays in the background.
                if self.multiplayer.modal.is_some() {
                    self.show_lobby();
                }
            }
            ServerMessage::Race {
                course,
                text,
                starts_in_ms,
                racers,
            } => {
                let start = received + Duration::from_millis(starts_in_ms.min(60_000));
                self.start_race(course, text, start, &racers);
            }
            ServerMessage::Progress { id, position, wpm } => {
                if let Some(racer) = online.race.as_mut().and_then(|r| r.progress.get_mut(&id)) {
                    *racer = (position, wpm);
                }
            }
            ServerMessage::Results { complete, results } => {
                let you = online.lobby.as_ref().map(|lobby| lobby.you);
                self.multiplayer.results = results
                    .into_iter()
                    .map(|result| Racer {
                        name: (Some(result.id) != you).then_some(result.name),
                        wpm: result.wpm,
                        accuracy: result.accuracy,
                    })
                    .collect();
                // The server's time limit ran out before the local player finished.
                if complete && let Some(race) = online.race.take() {
                    self.main.set_course(race.own_course);
                    self.main.restart();
                    self.page = Page::MultiplayerScore;
                }
            }
            ServerMessage::Unknown => {}
        }
    }

    fn start_race(
        &mut self,
        course: multiplayer::Course,
        text: String,
        start: Instant,
        racers: &[u32],
    ) {
        let mode = match course.mode {
            TestMode::Words => Mode::Words,
            TestMode::Time => Mode::Time,
        };
        // Scores are stored by course, so an unknown amount must not get that far.
        if !mode.amounts().contains(&course.amount)
            || text.is_empty()
            || text.chars().any(char::is_control)
        {
            self.disconnected("The race needs a newer version of Typerr.");
            return;
        }
        let own_course = self.own_course();
        let Some(online) = &mut self.online else {
            return;
        };
        let you = online.lobby.as_ref().map(|lobby| lobby.you);
        online.race = Some(Race {
            start,
            own_course,
            progress: racers
                .iter()
                .filter(|id| Some(**id) != you)
                .map(|id| (*id, (0, 0)))
                .collect(),
            reported_at: start,
            reported_position: 0,
        });
        let mut race_course = Course {
            mode,
            options: words::Options {
                punctuation: course.punctuation,
                numbers: course.numbers,
            },
            ..own_course
        };
        match mode {
            Mode::Words => race_course.word_target = course.amount,
            Mode::Time => race_course.time_limit_seconds = course.amount,
        }
        self.multiplayer.show(None);
        self.multiplayer.results.clear();
        self.main.set_course(race_course);
        self.main.replace(text);
        // Unlike a solo test, time runs from the shared start, not the first key.
        self.main.started = Some(start);
        self.main.deadline =
            (mode == Mode::Time).then(|| start + Duration::from_secs(course.amount.into()));
        self.page = Page::Typing;
    }

    /// Called with the frozen local score. Others may still be typing, so the
    /// score page fills in as the server reports them.
    pub(super) fn finish_race(&mut self) {
        let wpm = whole(self.main.score.wpm, 999.);
        let accuracy = whole(self.main.score.accuracy, 100.);
        self.send(ClientMessage::Finish { wpm, accuracy });
        let results = &mut self.multiplayer.results;
        results.push(Racer {
            name: None,
            wpm,
            accuracy,
        });
        // The server's order; its next message replaces this list.
        results.sort_by_key(|racer| std::cmp::Reverse((racer.wpm, racer.accuracy)));
        if let Some(race) = self.online.as_mut().and_then(|online| online.race.take()) {
            self.main.set_course(race.own_course);
        }
        self.page = Page::MultiplayerScore;
    }

    fn report_progress(&mut self, now: Instant) {
        let position = self.main.session.position();
        let wpm = whole(self.main.statistics.wpm(self.main.elapsed(now)), 999.);
        let Some(race) = self.online.as_mut().and_then(|o| o.race.as_mut()) else {
            return;
        };
        if position == race.reported_position
            || now.saturating_duration_since(race.reported_at) < PROGRESS_INTERVAL
        {
            return;
        }
        race.reported_at = now;
        race.reported_position = position;
        self.send(ClientMessage::Progress { position, wpm });
    }

    fn disconnected(&mut self, reason: &str) {
        let racing = self.racing();
        self.leave_lobby();
        // Finished results stay on screen; everywhere else the user should know.
        if self.page == Page::MultiplayerScore {
            return;
        }
        if racing || matches!(self.multiplayer.modal, Some(Modal::Lobby(_))) {
            self.multiplayer.show(Some(Modal::Choice));
        }
        self.multiplayer.notify(reason, true);
    }

    /// During a race only typing counts. Escape, Dashboard and Settings leave it.
    pub(super) fn allowed_in_race(&mut self, message: &Message, now: Instant) -> bool {
        use keyboard::{Key, key::Named};
        match message {
            Message::Native(Event::Keyboard(keyboard::Event::KeyPressed { key, .. }))
                if self.focused =>
            {
                match key {
                    Key::Named(Named::Escape) => {
                        self.leave_lobby();
                        false
                    }
                    Key::Named(Named::Tab) => false,
                    _ => self.race().is_some_and(|race| now >= race.start),
                }
            }
            Message::Native(_)
            | Message::Dashboard
            | Message::OpenSettings
            | Message::OpenConnection(_) => true,
            _ => false,
        }
    }

    pub(super) fn race_strip(&self, scale: f32) -> Element<'_, Message> {
        let Some(race) = self.race() else {
            return Space::new().into();
        };
        let now = Instant::now();
        let left = race.start.saturating_duration_since(now);
        let countdown = (!left.is_zero()).then(|| left.as_secs_f64().ceil() as u64);
        crate::ui::multiplayer::race_strip(countdown, self.standings(race, now), scale)
    }

    /// Furthest first. Racers who left the lobby are dropped.
    fn standings(&self, race: &Race, now: Instant) -> Vec<Standing> {
        let players = self
            .online
            .as_ref()
            .and_then(|online| online.lobby.as_ref())
            .map_or(&[][..], |lobby| &lobby.players);
        let mut standings = vec![(
            self.main.session.position(),
            Standing {
                name: self.user_name().into(),
                wpm: whole(self.main.statistics.wpm(self.main.elapsed(now)), 999.),
                local: true,
            },
        )];
        standings.extend(players.iter().filter_map(|player| {
            let (position, wpm) = *race.progress.get(&player.id)?;
            let name = player.name.clone();
            Some((
                position,
                Standing {
                    name,
                    wpm,
                    local: false,
                },
            ))
        }));
        standings.sort_by_key(|(position, _)| std::cmp::Reverse(*position));
        standings
            .into_iter()
            .map(|(_, standing)| standing)
            .collect()
    }
}

fn whole(value: f64, max: f64) -> u32 {
    value.round().clamp(0., max) as u32
}

fn lobby_view(lobby: &multiplayer::Lobby) -> Lobby {
    let alone = lobby.players.len() < 2;
    Lobby {
        code: lobby.code.clone(),
        capacity: lobby.capacity,
        players: lobby
            .players
            .iter()
            .map(|player| Player {
                name: player.name.clone(),
                average_wpm: player.average_wpm,
            })
            .collect(),
        status: if lobby.racing {
            "Waiting for the race to finish"
        } else if alone {
            "Share the code so others can join"
        } else if lobby.is_host() {
            "Everyone races the test you picked on the typing page"
        } else {
            "Waiting for the host to start"
        },
        can_start: lobby.is_host() && !alone && !lobby.racing,
    }
}

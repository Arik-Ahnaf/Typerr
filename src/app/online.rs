//! Online lobbies and races: connects the multiplayer worker to the pages.
//!
//! A race is an ordinary test with a shared text and start time. Typing stays
//! local; the server only relays positions and collects the results, which are
//! shown once and never saved.
use super::{App, Message, Page};
use crate::{
    settings::{Course, Mode},
    ui::{
        match_updater::Update,
        multiplayer::{AMOUNT_INPUT, Event as Action, Failure, Lobby, Modal, Player, RaceSettings},
        multiplayer_score::Racer,
    },
};
use iced::{Event, keyboard};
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
/// How long the Match-Updater reports an event before it returns to the state.
const NEWS_DURATION: Duration = Duration::from_secs(3);

pub(super) struct Online {
    pub connection: Connection,
    pub request: Request,
    /// The latest snapshot; `None` while still connecting.
    pub lobby: Option<multiplayer::Lobby>,
    /// The local player's settings for the races they host.
    settings: RaceSettings,
    /// The amount to return to with the other race type.
    other_amount: String,
    /// The local player's race, until they finish.
    pub race: Option<Race>,
    /// Racers without a result, whether or not the local player has finished.
    typing: Vec<u32>,
    news: Option<(Update, Instant)>,
}

impl Online {
    /// The player's own course becomes the settings of the races they host.
    pub fn new(connection: Connection, request: Request, own: Course) -> Self {
        let time = own.time_limit_seconds.min(multiplayer::RACE_SECONDS);
        let time = RaceSettings::new(TestMode::Time, time);
        let words = RaceSettings::new(TestMode::Words, own.word_target);
        let (settings, other) = match own.mode {
            Mode::Time => (time, words),
            Mode::Words => (words, time),
        };
        Self {
            connection,
            request,
            lobby: None,
            settings,
            other_amount: other.amount,
            race: None,
            typing: Vec::new(),
            news: None,
        }
    }

    /// The other players still in the lobby, as far as `ids` names them.
    fn others<'a>(&'a self, ids: &'a [u32]) -> impl Iterator<Item = &'a multiplayer::Player> {
        self.lobby.iter().flat_map(move |lobby| {
            let others = lobby.players.iter().filter(|player| player.id != lobby.you);
            others.filter(|player| ids.contains(&player.id))
        })
    }

    /// The next race's settings: the host's own, or the ones they shared.
    fn race_settings(&self) -> Option<RaceSettings> {
        let lobby = self.lobby.as_ref()?;
        if lobby.is_host() {
            Some(self.settings.clone())
        } else {
            lobby.course.map(RaceSettings::from)
        }
    }

    fn view(&self) -> Option<Lobby> {
        let lobby = self.lobby.as_ref()?;
        let players = lobby.players.iter().map(|player| Player {
            name: player.name.clone(),
            average_wpm: player.average_wpm,
        });
        Some(Lobby {
            code: lobby.code.clone(),
            capacity: lobby.capacity,
            players: players.collect(),
            settings: self.race_settings(),
            hosting: lobby.is_host(),
            has_company: lobby.players.len() >= 2,
        })
    }

    fn can_play(&self) -> bool {
        self.typing.is_empty()
            && self
                .lobby
                .as_ref()
                .is_some_and(|lobby| lobby.is_host() && lobby.players.len() >= 2 && !lobby.racing)
    }

    /// Who came or went since the last snapshot.
    fn note_players(&mut self, next: &multiplayer::Lobby, now: Instant) {
        let Some(last) = &self.lobby else { return };
        let missing = |from: &multiplayer::Lobby, player: &multiplayer::Player| {
            from.players.iter().all(|other| other.id != player.id)
        };
        let joined = next.players.iter().filter(|player| missing(last, player));
        let left = last.players.iter().filter(|player| missing(next, player));
        let news = joined
            .map(|player| Update::about(&player.name, "joined the lobby"))
            .chain(left.map(|player| Update::about(&player.name, "left the lobby")))
            .last();
        if let Some(news) = news {
            self.news = Some((news, now));
        }
    }

    /// Who finished since the last results.
    fn note_results(&mut self, results: &[multiplayer::RaceResult], now: Instant) {
        let you = self.lobby.as_ref().map(|lobby| lobby.you);
        let finished = results
            .iter()
            .rfind(|result| Some(result.id) != you && self.typing.contains(&result.id));
        if let Some(result) = finished {
            self.news = Some((Update::about(&result.name, "finished typing"), now));
        }
        self.typing
            .retain(|id| results.iter().all(|result| result.id != *id));
    }
}

pub(super) struct Race {
    start: Instant,
    /// The local player's own choices, restored after the host's course.
    own_course: Course,
    racers: usize,
    /// Latest position of the other racers.
    progress: BTreeMap<u32, usize>,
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

    /// The race pages: gathering in the lobby, counting down, or typing.
    pub(super) fn on_race_page(&self) -> bool {
        self.page == Page::Typing
            && self.multiplayer.modal.is_none()
            && self
                .online
                .as_ref()
                .is_some_and(|online| online.lobby.is_some() || online.race.is_some())
    }

    /// For the host between races, whether one can start. `None` for guests.
    pub(super) fn host_can_play(&self) -> Option<bool> {
        let online = self.online.as_ref()?;
        let hosting = online.race.is_none() && online.lobby.as_ref()?.is_host();
        hosting.then(|| online.can_play())
    }

    /// The name on the race pages, which the lobby may show without some characters.
    pub(super) fn shown_name(&self) -> &str {
        self.online
            .as_ref()
            .and_then(|online| online.lobby.as_ref())
            .and_then(|lobby| lobby.players.iter().find(|player| player.id == lobby.you))
            .map_or(self.user_name(), |player| &player.name)
    }

    /// Connects, unless the player first has to agree to a changed name.
    pub(super) fn connect(&mut self, request: Request) {
        let name = multiplayer::online_name(self.user_name());
        if name == self.user_name() {
            self.connect_as(request, name);
        } else {
            self.multiplayer.show(Some(Modal::Renamed(request, name)));
        }
    }

    pub(super) fn connect_as(&mut self, request: Request, name: String) {
        let Some(server) = self.multiplayer_server.clone() else {
            self.fail_to_connect(request, "Multiplayer is not available");
            return;
        };
        let history = self.score_writer.as_ref().map(ScoreWriter::dashboard);
        let average = move || {
            let data = history?.recv_timeout(Duration::from_secs(2)).ok()?.ok()?;
            Some(data.summary.average_wpm?.round().clamp(0., 999.) as u32)
        };
        self.multiplayer
            .show(Some(Modal::Connecting(request.clone())));
        let own = self.main.course();
        let (mode, amount) = match own.mode {
            Mode::Words => (TestMode::Words, own.word_target),
            Mode::Time => (
                TestMode::Time,
                own.time_limit_seconds.min(multiplayer::RACE_SECONDS),
            ),
        };
        let course = multiplayer::Course {
            mode,
            amount,
            punctuation: own.options.punctuation,
            numbers: own.options.numbers,
        };
        let connection = Connection::open(server, request.clone(), name, course, average);
        self.online = Some(Online::new(connection, request, own));
    }

    /// What the next race will run, once the host's settings are valid.
    fn hosted_course(&self) -> Option<multiplayer::Course> {
        let settings = &self.online.as_ref()?.settings;
        let options = self.main.options;
        Some(multiplayer::Course {
            mode: settings.mode,
            amount: settings.valid_amount()?,
            punctuation: options.punctuation,
            numbers: options.numbers,
        })
    }

    /// Changes the host's race settings and shows them to the guests. An amount
    /// that no race can have stays with the host until it is corrected.
    fn edit_settings(&mut self, edit: impl FnOnce(&mut Online)) {
        let Some(online) = self.online.as_mut() else {
            return;
        };
        if !online
            .lobby
            .as_ref()
            .is_some_and(multiplayer::Lobby::is_host)
        {
            return;
        }
        let before = online.settings.clone();
        edit(online);
        if online.settings == before {
            return;
        }
        // An older server would close the connection over the unknown message.
        let shared = online.lobby.as_ref().is_some_and(|l| l.course.is_some());
        if let Some(view) = online.view() {
            self.multiplayer.show_lobby(view);
        }
        if shared && let Some(course) = self.hosted_course() {
            self.send(ClientMessage::Settings { course });
        }
    }

    pub(super) fn select_race_type(&mut self, mode: TestMode) {
        self.edit_settings(|online| {
            if online.settings.mode != mode {
                online.settings.mode = mode;
                std::mem::swap(&mut online.settings.amount, &mut online.other_amount);
            }
        });
    }

    pub(super) fn edit_race_amount(&mut self, value: &str) {
        self.edit_settings(|online| online.settings.edit_amount(value));
        self.multiplayer.focus(Action::EditAmount);
    }

    /// Takes the host to the race page, or to the amount that needs correcting.
    pub(super) fn confirm_settings(&mut self) {
        let Some(Modal::Lobby(lobby)) = &self.multiplayer.modal else {
            return;
        };
        if lobby.can_start() {
            self.multiplayer.show(None);
        } else if lobby.hosting && !lobby.valid_settings() {
            self.multiplayer.focus(Action::EditAmount);
            self.settings_task = iced::widget::operation::focus(AMOUNT_INPUT);
        }
    }

    /// The race page's counter while the lobby waits there for a race.
    pub(super) fn waiting_monitor(&self) -> Option<String> {
        let online = self
            .online
            .as_ref()
            .filter(|online| online.race.is_none())?;
        let settings = online.race_settings()?;
        Some(match settings.mode {
            TestMode::Words => format!("0/{}", settings.amount),
            TestMode::Time => format!("{}s", settings.amount),
        })
    }

    fn fail_to_connect(&mut self, request: Request, reason: &str) {
        self.multiplayer.show(Some(Modal::Failed(Failure {
            title: match request {
                Request::Create => "Failed to create lobby",
                Request::Join(_) => "Failed to join lobby",
            },
            reason: reason.into(),
            retry: Some(request),
        })));
    }

    /// Dropping the connection tells the server. A running race is abandoned.
    pub(super) fn leave_lobby(&mut self) {
        if let Some(race) = self.online.take().and_then(|online| online.race) {
            self.main.set_course(race.own_course);
            self.main.restart();
        }
    }

    /// The lobby buttons on the race and score pages.
    pub(super) fn handle_lobby(&mut self, action: Action) {
        match action {
            Action::Play if self.host_can_play() == Some(true) => self.request_race(),
            Action::Disband if self.host_can_play().is_some() => {
                self.send(ClientMessage::Disband);
                self.leave_lobby();
            }
            Action::Leave => {
                self.leave_lobby();
                if self.page == Page::MultiplayerScore {
                    self.main.restart();
                    self.page = Page::Typing;
                }
            }
            _ => {}
        }
    }

    fn request_race(&mut self) {
        let Some(course) = self.hosted_course() else {
            return;
        };
        self.send(ClientMessage::Start {
            course,
            text: words::generate(&mut rand::rng(), self.main.options),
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
                    self.receive(message, received, now);
                }
                Ok(multiplayer::Event::Closed(reason)) => self.disconnected(&reason),
                Err(TryRecvError::Disconnected) => self.disconnected(multiplayer::LOST),
                Err(TryRecvError::Empty) => break,
            }
        }
        self.report_progress(now);
    }

    fn receive(&mut self, message: ServerMessage, received: Instant, now: Instant) {
        let Some(online) = &mut self.online else {
            return;
        };
        match message {
            ServerMessage::Lobby(lobby) => {
                online.note_players(&lobby, now);
                let entered = online.lobby.is_none();
                online.lobby = Some(lobby);
                if (entered || matches!(self.multiplayer.modal, Some(Modal::Lobby(_))))
                    && let Some(view) = online.view()
                {
                    self.multiplayer.show_lobby(view);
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
            ServerMessage::Progress { id, position, .. } => {
                if let Some(racer) = online.race.as_mut().and_then(|r| r.progress.get_mut(&id)) {
                    *racer = position;
                }
            }
            ServerMessage::Results { complete, results } => {
                online.note_results(&results, now);
                if complete {
                    online.typing.clear();
                }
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
        // A newer version may offer courses that this one cannot run.
        if !course.is_playable() || text.is_empty() || text.chars().any(char::is_control) {
            self.disconnected("The race needs a newer version of Typerr");
            return;
        }
        let own_course = self.own_course();
        let Some(online) = &mut self.online else {
            return;
        };
        let you = online.lobby.as_ref().map(|lobby| lobby.you);
        online.typing = racers.to_vec();
        online.news = None;
        online.race = Some(Race {
            start,
            own_course,
            racers: racers.len(),
            progress: racers
                .iter()
                .filter(|id| Some(**id) != you)
                .map(|id| (*id, 0))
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
            Mode::Time => {
                race_course.time_limit_seconds = course.amount.min(multiplayer::RACE_SECONDS);
            }
        }
        self.multiplayer.show(None);
        self.multiplayer.results.clear();
        self.multiplayer.ended = None;
        self.main.set_course(race_course);
        self.main.replace(text);
        // Unlike a solo test, time runs from the shared start, not the first key.
        self.main.started = Some(start);
        let seconds = match mode {
            Mode::Words => multiplayer::RACE_SECONDS,
            Mode::Time => race_course.time_limit_seconds,
        };
        self.main.deadline = Some(start + Duration::from_secs(seconds.into()));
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
        let accuracy = whole(self.main.statistics.accuracy(), 100.);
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
        self.send(ClientMessage::Progress {
            position,
            wpm,
            accuracy,
        });
    }

    fn disconnected(&mut self, reason: &str) {
        let Some(online) = &mut self.online else {
            return;
        };
        let request = online.request.clone();
        let code = online.lobby.as_ref().map(|lobby| lobby.code.clone());
        let connecting = code.is_none() && online.race.is_none();
        self.leave_lobby();
        if connecting {
            self.fail_to_connect(request, reason);
        } else if self.page == Page::MultiplayerScore {
            // Finished results stay on screen.
            self.multiplayer.ended = Some(reason.into());
        } else {
            // Only a dropped connection leaves a lobby worth going back to.
            let retry = code.filter(|_| reason == multiplayer::LOST);
            self.multiplayer.show(Some(Modal::Failed(Failure {
                title: "Disconnected from the lobby",
                reason: reason.into(),
                retry: retry.map(Request::Join),
            })));
        }
    }

    /// On the race pages only typing counts, and only once the race has started.
    /// Escape, Dashboard and Settings leave the lobby.
    pub(super) fn allowed_in_lobby(&mut self, message: &Message, now: Instant) -> bool {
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
            | Message::Multiplayer(_)
            | Message::OpenConnection(_) => true,
            _ => false,
        }
    }

    /// What the Match-Updater says: the countdown, a recent event, or else what
    /// the race or lobby is waiting for.
    pub(super) fn match_update(&self, now: Instant) -> Update {
        let Some(online) = &self.online else {
            return Update::plain(self.multiplayer.ended.as_deref().unwrap_or_default());
        };
        if let Some(race) = &online.race {
            let left = race.start.saturating_duration_since(now);
            if !left.is_zero() {
                let seconds = left.as_secs_f64().ceil();
                return Update::plain(format!("Race starts in {seconds}"));
            }
        }
        if let Some((news, since)) = &online.news
            && now.saturating_duration_since(*since) < NEWS_DURATION
        {
            return news.clone();
        }
        if let Some(race) = &online.race {
            return self.race_update(online, race);
        }
        let mut typing = online.others(&online.typing);
        match (typing.next(), typing.count()) {
            (Some(player), 0) => Update::about(&player.name, "is still typing"),
            (Some(_), more) => Update::plain(format!("Waiting for {} players to finish", more + 1)),
            (None, _) => match &online.lobby {
                Some(lobby) if lobby.is_host() => {
                    Update::plain(format!("Lobby code: {}", lobby.code))
                }
                _ => Update::plain("Waiting for the host to start"),
            },
        }
    }

    /// Who is ahead, until somebody finishes.
    fn race_update(&self, online: &Online, race: &Race) -> Update {
        let finished = race.racers.saturating_sub(online.typing.len());
        if finished > 0 {
            return Update::plain(format!("{finished} of {} finished", race.racers));
        }
        let position = self.main.session.position();
        let leader = online
            .others(&online.typing)
            .filter_map(|player| Some((race.progress.get(&player.id)?, player)))
            .filter(|(other, _)| **other > position)
            .max_by_key(|(other, _)| **other);
        match leader {
            Some((_, player)) => Update::about(&player.name, "is in the lead"),
            None if position > 0 => Update::plain("You are in the lead"),
            None => Update::plain("Go!"),
        }
    }
}

fn whole(value: f64, max: f64) -> u32 {
    value.round().clamp(0., max) as u32
}

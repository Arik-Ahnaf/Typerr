//! Multiplayer connection: the messages shared with `server/` and the network
//! worker that carries them. Independent of Iced.
//!
//! `server/src/protocol.ts` holds the other side of these types; change both together.
use crate::storage::TestMode;
use serde::{Deserialize, Serialize};
use std::{
    net::{TcpStream, ToSocketAddrs},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};
use tungstenite::{
    Error, HandshakeError, Message, WebSocket, client::IntoClientRequest, http,
    protocol::WebSocketConfig, stream::MaybeTlsStream,
};
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

/// The deployed server. Released apps keep using this address, so it must stay up.
const SERVER: &str = "wss://typerr-multiplayer.onlyforworldwideaccess.workers.dev";
/// Overrides `SERVER`, for example `ws://localhost:8787` for `npm run dev`.
pub const SERVER_VARIABLE: &str = "TYPERR_SERVER";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REPLY_TIMEOUT: Duration = Duration::from_secs(10);
/// How often the worker looks for incoming messages; outgoing ones wake it at once.
const POLL: Duration = Duration::from_millis(15);
const PING_INTERVAL: Duration = Duration::from_secs(15);
const SILENCE_LIMIT: Duration = Duration::from_secs(40);
const MAX_MESSAGE: usize = 64 * 1024;

/// Every race ends this long after it starts, whatever its course.
/// The server has the same limit.
pub const RACE_SECONDS: u16 = 60;

/// The shortest and longest race of each mode, in seconds or words.
pub const fn limits(mode: TestMode) -> (u16, u16) {
    match mode {
        TestMode::Time => (1, RACE_SECONDS),
        TestMode::Words => (10, 500),
    }
}

/// The server's close code for a lobby its host ended.
const DISBANDED_CODE: u16 = 4001;

pub const DISBANDED: &str = "The host disbanded the lobby";
pub const LOST: &str = "Lost the connection to the multiplayer server";
const UNREACHABLE: &str = "Could not reach the multiplayer server";

pub fn server() -> String {
    std::env::var(SERVER_VARIABLE)
        .ok()
        .filter(|server| !server.is_empty())
        .unwrap_or_else(|| SERVER.into())
}

/// The name to race under. The server refuses control, invisible and unassigned
/// characters (Unicode category C), such as the joiners inside some emoji.
pub fn online_name(name: &str) -> String {
    let allowed: String = name
        .chars()
        .filter(|c| c.general_category_group() != GeneralCategoryGroup::Other)
        .collect();
    match allowed.trim() {
        "" => "Player".into(),
        allowed => allowed.into(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Course {
    pub mode: TestMode,
    pub amount: u16,
    pub punctuation: bool,
    pub numbers: bool,
}

impl Course {
    /// Whether this version can run the course. Hosts on 2.4.0 may ask for 120
    /// seconds, which `RACE_SECONDS` then cuts short.
    pub fn is_playable(&self) -> bool {
        let (min, max) = limits(self.mode);
        (min..=max).contains(&self.amount) || (self.mode == TestMode::Time && self.amount == 120)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub id: u32,
    pub name: String,
    pub average_wpm: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Lobby {
    pub code: String,
    /// The local player's id.
    pub you: u32,
    pub capacity: usize,
    pub racing: bool,
    /// In joining order; the first player is the host.
    pub players: Vec<Player>,
    /// The host's race settings. Missing while the host's app or the server is
    /// too old to share them.
    pub course: Option<Course>,
}

impl Lobby {
    pub fn is_host(&self) -> bool {
        self.players.first().is_some_and(|host| host.id == self.you)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RaceResult {
    pub id: u32,
    pub name: String,
    pub wpm: u32,
    pub accuracy: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ClientMessage {
    Hello {
        name: String,
        average_wpm: Option<u32>,
        /// Shown to the lobby whenever this player is its host.
        course: Course,
    },
    /// Replaces the course from `Hello`. Older servers do not know this message.
    Settings {
        course: Course,
    },
    Start {
        course: Course,
        text: String,
    },
    /// Speed and accuracy stand in for a finish that never arrives.
    Progress {
        position: usize,
        wpm: u32,
        accuracy: u32,
    },
    Finish {
        wpm: u32,
        accuracy: u32,
    },
    /// Only the host's counts: it ends the lobby for everyone.
    Disband,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ServerMessage {
    Lobby(Lobby),
    Race {
        course: Course,
        text: String,
        starts_in_ms: u64,
        racers: Vec<u32>,
    },
    Progress {
        id: u32,
        position: usize,
        wpm: u32,
    },
    Results {
        #[serde(rename = "final")]
        complete: bool,
        results: Vec<RaceResult>,
    },
    /// Sent by a newer server; ignored.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// `received` keeps the shared countdown exact however late the UI polls.
    Message {
        message: ServerMessage,
        received: Instant,
    },
    /// The connection failed or ended, with a sentence for the user. Always the last event.
    Closed(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Create,
    Join(String),
}

/// Dropping the connection leaves the lobby.
#[derive(Debug)]
pub struct Connection {
    pub commands: Sender<ClientMessage>,
    pub events: Receiver<Event>,
}

impl Connection {
    /// Connects in the background. `average_wpm` also runs there, so it may wait.
    pub fn open(
        server: String,
        request: Request,
        name: String,
        course: Course,
        average_wpm: impl FnOnce() -> Option<u32> + Send + 'static,
    ) -> Self {
        let (commands, outgoing) = mpsc::channel();
        let (incoming, events) = mpsc::channel();
        std::thread::spawn(move || {
            let result = connect(&server, &request).and_then(|mut socket| {
                let average_wpm = average_wpm();
                let hello = ClientMessage::Hello {
                    name,
                    average_wpm,
                    course,
                };
                write(&mut socket, &hello)?;
                exchange(&mut socket, &outgoing, &incoming)
            });
            if let Err(message) = result {
                let _ = incoming.send(Event::Closed(message));
            }
        });
        Self { commands, events }
    }
}

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;
type Result<T> = std::result::Result<T, String>;

/// Logs the cause and returns the sentence shown to the user.
fn failure(message: &str, cause: impl std::fmt::Display) -> String {
    eprintln!("Multiplayer: {cause}");
    message.into()
}

fn connect(server: &str, request: &Request) -> Result<Socket> {
    let mut url = format!("{}/v1/rooms", server.trim_end_matches('/'));
    if let Request::Join(code) = request {
        url = format!("{url}/{code}");
    }
    let mut request = url
        .into_client_request()
        .map_err(|error| failure(UNREACHABLE, error))?;
    // Cloudflare rejects clients on workers.dev that do not name themselves.
    request.headers_mut().insert(
        http::header::USER_AGENT,
        http::HeaderValue::from_static(concat!("Typerr/", env!("CARGO_PKG_VERSION"))),
    );
    let secure = request.uri().scheme_str() == Some("wss");
    let port = request
        .uri()
        .port_u16()
        .unwrap_or(if secure { 443 } else { 80 });
    let host = request.uri().host().unwrap_or_default().to_owned();
    let stream = tcp(&host, port).map_err(|error| failure(UNREACHABLE, error))?;
    let config = WebSocketConfig::default()
        .read_buffer_size(16 * 1024)
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE));
    match tungstenite::client_tls_with_config(request, stream, Some(config), None) {
        Ok((socket, _)) => Ok(socket),
        Err(HandshakeError::Failure(Error::Http(response))) => Err(failure(
            match response.status().as_u16() {
                403 => "That lobby is full",
                404 => "Check the lobby code and try again",
                409 => "That lobby is in a race. Try again when it ends.",
                429 => "Too many attempts. Wait a minute and try again.",
                _ => "The multiplayer server refused the connection",
            },
            response.status(),
        )),
        Err(error) => Err(failure(UNREACHABLE, error)),
    }
}

fn tcp(host: &str, port: u16) -> std::io::Result<TcpStream> {
    let mut last = std::io::Error::other("the server name has no address");
    for address in (host, port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
            Ok(stream) => {
                stream.set_nodelay(true)?;
                stream.set_read_timeout(Some(REPLY_TIMEOUT))?;
                stream.set_write_timeout(Some(REPLY_TIMEOUT))?;
                return Ok(stream);
            }
            Err(error) => last = error,
        }
    }
    Err(last)
}

/// Runs until the app drops the connection (`Ok`) or the connection ends.
fn exchange(
    socket: &mut Socket,
    outgoing: &Receiver<ClientMessage>,
    incoming: &Sender<Event>,
) -> Result<()> {
    let mut heard = Instant::now();
    let mut pinged = Instant::now();
    loop {
        match outgoing.recv_timeout(POLL) {
            Ok(message) => write(socket, &message)?,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                let _ = socket.close(None);
                let _ = socket.flush();
                return Ok(());
            }
        }
        blocking(socket, false)?;
        loop {
            let message = match socket.read() {
                Ok(Message::Text(text)) => text,
                Ok(Message::Close(Some(frame))) if u16::from(frame.code) == DISBANDED_CODE => {
                    return Err(DISBANDED.into());
                }
                Ok(Message::Close(frame)) => {
                    let reason = frame.map_or("closed".into(), |frame| frame.to_string());
                    return Err(failure(LOST, reason));
                }
                Ok(_) => {
                    heard = Instant::now();
                    continue;
                }
                Err(Error::Io(error)) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(error) => return Err(failure(LOST, error)),
            };
            heard = Instant::now();
            let message = serde_json::from_str(&message).map_err(|error| failure(LOST, error))?;
            let event = Event::Message {
                message,
                received: heard,
            };
            if incoming.send(event).is_err() {
                return Ok(());
            }
        }
        blocking(socket, true)?;
        if heard.elapsed() > SILENCE_LIMIT {
            return Err(failure(LOST, "no answer to pings"));
        }
        if pinged.elapsed() > PING_INTERVAL {
            pinged = Instant::now();
            socket
                .send(Message::Ping(Default::default()))
                .map_err(|error| failure(LOST, error))?;
        }
    }
}

fn write(socket: &mut Socket, message: &ClientMessage) -> Result<()> {
    let json = serde_json::to_string(message).map_err(|error| failure(LOST, error))?;
    socket
        .send(Message::text(json))
        .map_err(|error| failure(LOST, error))
}

/// Reads poll without blocking, while writes wait until they are done.
fn blocking(socket: &Socket, blocking: bool) -> Result<()> {
    let stream = match socket.get_ref() {
        MaybeTlsStream::Plain(stream) => stream,
        MaybeTlsStream::Rustls(stream) => &stream.sock,
        _ => return Ok(()),
    };
    stream
        .set_nonblocking(!blocking)
        .map_err(|error| failure(LOST, error))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Write, net::TcpListener};

    const WAIT: Duration = Duration::from_secs(5);
    const COURSE: Course = Course {
        mode: TestMode::Time,
        amount: 30,
        punctuation: true,
        numbers: false,
    };

    fn open(listener: &TcpListener, request: Request) -> Connection {
        let server = format!("ws://{}", listener.local_addr().unwrap());
        Connection::open(server, request, "Ann".into(), COURSE, || Some(80))
    }

    #[test]
    fn courses_stay_within_the_limits_of_a_race() {
        for (mode, amounts, playable) in [
            (TestMode::Time, [1, 45, 60, 120], true),
            (TestMode::Time, [0, 61, 119, 121], false),
            (TestMode::Words, [10, 11, 120, 500], true),
            (TestMode::Words, [0, 9, 501, u16::MAX], false),
        ] {
            for amount in amounts {
                let course = Course {
                    mode,
                    amount,
                    ..COURSE
                };
                assert_eq!(course.is_playable(), playable, "{course:?}");
            }
        }
    }

    #[test]
    fn online_names_lose_only_what_the_server_refuses() {
        for (name, online) in [
            ("Zoë 李 👩", "Zoë 李 👩"),
            ("র\u{200d}্যাম", "র্যাম"),
            ("👩\u{200d}💻 Dev", "👩💻 Dev"),
            ("\u{202e}Ann\u{ad} \u{feff}", "Ann"),
            ("\u{200b}\u{200d}", "Player"),
        ] {
            assert_eq!(online_name(name), online);
        }
    }

    #[test]
    fn messages_match_the_server_protocol() {
        let json = |message: &ClientMessage| serde_json::to_value(message).unwrap();
        assert_eq!(
            json(&ClientMessage::Hello {
                name: "Ann".into(),
                average_wpm: None,
                course: COURSE
            }),
            serde_json::json!({
                "type": "hello", "name": "Ann", "averageWpm": null,
                "course": {
                    "mode": "time", "amount": 30, "punctuation": true, "numbers": false
                }
            })
        );
        let course = COURSE;
        assert_eq!(
            json(&ClientMessage::Settings { course }),
            serde_json::json!({
                "type": "settings",
                "course": {
                    "mode": "time", "amount": 30, "punctuation": true, "numbers": false
                }
            })
        );
        assert_eq!(
            json(&ClientMessage::Start {
                course,
                text: "a b".into()
            }),
            serde_json::json!({
                "type": "start",
                "text": "a b",
                "course": {
                    "mode": "time", "amount": 30, "punctuation": true, "numbers": false
                }
            })
        );
        assert_eq!(
            json(&ClientMessage::Disband),
            serde_json::json!({ "type": "disband" })
        );
        let parse = |source: &str| serde_json::from_str::<ServerMessage>(source).unwrap();
        assert_eq!(
            parse(
                r#"{"type":"race","text":"a b","startsInMs":4000,"racers":[1,2],
                "course":{"mode":"time","amount":30,"punctuation":true,"numbers":false}}"#
            ),
            ServerMessage::Race {
                course,
                text: "a b".into(),
                starts_in_ms: 4000,
                racers: vec![1, 2]
            }
        );
        assert_eq!(
            parse(
                r#"{"type":"results","final":true,
                "results":[{"id":2,"name":"Bob","wpm":90,"accuracy":97}]}"#
            ),
            ServerMessage::Results {
                complete: true,
                results: vec![RaceResult {
                    id: 2,
                    name: "Bob".into(),
                    wpm: 90,
                    accuracy: 97
                }]
            }
        );
        assert_eq!(parse(r#"{"type":"emote","id":1}"#), ServerMessage::Unknown);
    }

    #[test]
    fn worker_greets_relays_both_ways_and_leaves_when_dropped() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let connection = open(&listener, Request::Join("123456".into()));
        let mut path = String::new();
        #[allow(clippy::result_large_err)] // The library fixes this callback's type.
        let mut server = tungstenite::accept_hdr(
            listener.accept().unwrap().0,
            |request: &tungstenite::handshake::server::Request, response| {
                path = request.uri().path().into();
                let agent = request.headers()[http::header::USER_AGENT].to_str();
                assert!(agent.unwrap().starts_with("Typerr/"));
                Ok(response)
            },
        )
        .unwrap();
        assert_eq!(path, "/v1/rooms/123456");
        assert_eq!(
            server.read().unwrap().to_text().unwrap(),
            concat!(
                r#"{"type":"hello","name":"Ann","averageWpm":80,"course":"#,
                r#"{"mode":"time","amount":30,"punctuation":true,"numbers":false}}"#
            )
        );
        server
            .send(Message::text(
                r#"{"type":"lobby","code":"123456","you":2,"capacity":10,"racing":false,
                "players":[{"id":1,"name":"Bob","averageWpm":null},
                {"id":2,"name":"Ann","averageWpm":80}]}"#,
            ))
            .unwrap();
        let Event::Message {
            message: ServerMessage::Lobby(lobby),
            ..
        } = connection.events.recv_timeout(WAIT).unwrap()
        else {
            panic!("expected a lobby");
        };
        assert_eq!((lobby.players.len(), lobby.is_host()), (2, false));
        assert_eq!(lobby.course, None, "from an older server");
        connection
            .commands
            .send(ClientMessage::Progress {
                position: 4,
                wpm: 60,
                accuracy: 98,
            })
            .unwrap();
        assert_eq!(
            server.read().unwrap().to_text().unwrap(),
            r#"{"type":"progress","position":4,"wpm":60,"accuracy":98}"#
        );
        drop(connection);
        assert!(server.read().unwrap().is_close());
    }

    #[test]
    fn refused_and_lost_connections_explain_themselves() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let connection = open(&listener, Request::Join("999999".into()));
        let (mut stream, _) = listener.accept().unwrap();
        // Read the request first, or closing the socket could discard the answer.
        std::io::Read::read(&mut stream, &mut [0; 4096]).unwrap();
        stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n")
            .unwrap();
        assert_eq!(
            connection.events.recv_timeout(WAIT).unwrap(),
            Event::Closed("Check the lobby code and try again".into())
        );

        let connection = open(&listener, Request::Create);
        let mut server = tungstenite::accept(listener.accept().unwrap().0).unwrap();
        server.read().unwrap();
        drop(server);
        assert_eq!(
            connection.events.recv_timeout(WAIT).unwrap(),
            Event::Closed(LOST.into())
        );

        let connection = open(&listener, Request::Create);
        let mut server = tungstenite::accept(listener.accept().unwrap().0).unwrap();
        server.read().unwrap();
        let frame = tungstenite::protocol::CloseFrame {
            code: DISBANDED_CODE.into(),
            reason: "Disbanded".into(),
        };
        server.close(Some(frame)).unwrap();
        assert_eq!(
            connection.events.recv_timeout(WAIT).unwrap(),
            Event::Closed(DISBANDED.into())
        );

        drop(listener);
        let connection = Connection::open(
            "ws://127.0.0.1:1".into(),
            Request::Create,
            "Ann".into(),
            COURSE,
            || None,
        );
        assert_eq!(
            connection.events.recv_timeout(WAIT).unwrap(),
            Event::Closed(UNREACHABLE.into())
        );
    }
}

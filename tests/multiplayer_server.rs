//! Runs the app's connection against a real race server: the deployed one, or
//! the one in `TYPERR_SERVER`. See "Multiplayer Server" in BUILD.md.
use std::{thread::sleep, time::Duration};
use typerr::{
    multiplayer::{
        ClientMessage, Connection, Course, DISBANDED, Event, Lobby, Request, ServerMessage, server,
    },
    storage::TestMode,
};

const COURSE: Course = Course {
    mode: TestMode::Words,
    amount: 10,
    punctuation: false,
    numbers: false,
};

fn open(request: Request, name: &str) -> Connection {
    Connection::open(server(), request, name.into(), COURSE, || Some(80))
}

/// Waits for the first message that `pick` accepts.
fn next<T>(connection: &Connection, pick: impl Fn(ServerMessage) -> Option<T>) -> T {
    loop {
        match connection.events.recv_timeout(Duration::from_secs(10)) {
            Ok(Event::Message { message, .. }) => {
                if let Some(value) = pick(message) {
                    return value;
                }
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}

fn lobby_of(connection: &Connection, count: usize) -> Lobby {
    next(connection, |message| match message {
        ServerMessage::Lobby(lobby) if lobby.players.len() == count => Some(lobby),
        _ => None,
    })
}

#[test]
#[ignore = "needs a running race server"]
fn two_players_race_and_a_wrong_code_is_refused() {
    let host = open(Request::Create, "Ann");
    let code = lobby_of(&host, 1).code;
    let guest = open(Request::Join(code.clone()), "Bob");
    assert!(lobby_of(&host, 2).is_host());
    let lobby = lobby_of(&guest, 2);
    assert!(!lobby.is_host());
    assert_eq!(lobby.course, Some(COURSE));
    // A length outside the solo presets, which the guests see at once.
    let course = Course {
        mode: TestMode::Time,
        amount: 45,
        ..COURSE
    };
    host.commands
        .send(ClientMessage::Settings { course })
        .unwrap();
    assert_eq!(lobby_of(&guest, 2).course, Some(course));

    let start = ClientMessage::Start {
        course,
        text: ["word"; 20].join(" "),
    };
    host.commands.send(start).unwrap();
    let wait = next(&guest, |message| match message {
        ServerMessage::Race { starts_in_ms, .. } => Some(starts_in_ms),
        _ => None,
    });
    guest
        .commands
        .send(ClientMessage::Progress {
            position: 5,
            wpm: 70,
            accuracy: 96,
        })
        .unwrap();
    next(&host, |message| {
        matches!(message, ServerMessage::Progress { id: 2, .. }).then_some(())
    });
    sleep(Duration::from_millis(wait + 200));
    for (connection, wpm) in [(&host, 80), (&guest, 95)] {
        let finish = ClientMessage::Finish { wpm, accuracy: 97 };
        connection.commands.send(finish).unwrap();
    }
    for connection in [&host, &guest] {
        let results = next(connection, |message| match message {
            ServerMessage::Results {
                complete: true,
                results,
            } => Some(results),
            _ => None,
        });
        let names: Vec<_> = results.iter().map(|result| result.name.as_str()).collect();
        assert_eq!(names, ["Bob", "Ann"]);
    }
    drop(guest);
    assert_eq!(lobby_of(&host, 1).players[0].name, "Ann");

    let guest = open(Request::Join(code), "Bob");
    lobby_of(&host, 2);
    host.commands.send(ClientMessage::Disband).unwrap();
    let closed = loop {
        match guest.events.recv_timeout(Duration::from_secs(10)) {
            Ok(Event::Closed(reason)) => break reason,
            Ok(_) => {}
            other => panic!("unexpected {other:?}"),
        }
    };
    assert_eq!(closed, DISBANDED);

    let refused = open(Request::Join("000000".into()), "Cat");
    assert_eq!(
        refused.events.recv_timeout(Duration::from_secs(10)),
        Ok(Event::Closed("Check the lobby code and try again".into()))
    );
}

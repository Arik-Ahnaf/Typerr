import { DurableObject } from "cloudflare:workers";
import {
  CAPACITY,
  COUNTDOWN_MS,
  DISBANDED,
  MIN_RACERS,
  parse,
  raceMs,
  type ClientMessage,
  type Course,
  type Player,
  type Result,
  type ServerMessage,
} from "./protocol";

/** Kept with each connection. A player without a name has not said hello yet. */
interface Connection {
  id: number;
  name?: string;
  averageWpm?: number | null;
  /** The settings for races this player hosts. */
  course?: Course;
  /** The last progress report, and when it came. It may be from an earlier race. */
  latest?: { at: number; wpm: number; accuracy: number };
}

/** Time for the last results to arrive once a race is over. */
const GRACE_MS = 5_000;

/** Everything else the room must remember while it hibernates. */
interface RoomState {
  code: string;
  nextId: number;
  race?: { startsAt: number; endsAt: number; racers: number[]; results: Result[] };
}

/**
 * One lobby and its races, named by its code. The room exists while somebody is
 * connected: the last player to leave deletes it and frees the code.
 */
export class Room extends DurableObject<Env> {
  /** The Worker calls `/create/<code>` or `/join/<code>` with a WebSocket upgrade. */
  override async fetch(request: Request): Promise<Response> {
    const [, action, code = ""] = new URL(request.url).pathname.split("/");
    const connected = this.sockets().length;
    let room = this.load();
    // A room nobody is connected to was left behind by a crash or a deployment.
    if (connected === 0) room = undefined;
    if (action === "create") {
      if (room) return new Response("Code in use", { status: 409 });
      room = { code, nextId: 1 };
    } else {
      if (!room) return new Response("No such lobby", { status: 404 });
      if (room.race) return new Response("Race in progress", { status: 409 });
      if (connected >= CAPACITY) return new Response("Lobby is full", { status: 403 });
    }
    const { 0: client, 1: server } = new WebSocketPair();
    this.ctx.acceptWebSocket(server);
    server.serializeAttachment({ id: room.nextId } satisfies Connection);
    room.nextId += 1;
    this.save(room);
    return new Response(null, { status: 101, webSocket: client });
  }

  override async webSocketMessage(socket: WebSocket, data: string | ArrayBuffer) {
    const message = parse(data);
    const room = this.load();
    if (!message || !room) {
      socket.close(1008, "Unexpected message");
      return this.leave(socket);
    }
    await this.handle(socket, room, message);
  }

  override async webSocketClose(socket: WebSocket) {
    socket.close();
    await this.leave(socket);
  }

  override async webSocketError(socket: WebSocket) {
    await this.leave(socket);
  }

  /** The race is over, but some apps never said so. Their last report has to do. */
  override async alarm() {
    const room = this.load();
    if (!room?.race) return;
    const { startsAt, endsAt, racers, results } = room.race;
    for (const { id, name, latest } of this.sockets().map(connection)) {
      if (name === undefined || !racers.includes(id)) continue;
      if (results.some((result) => result.id === id)) continue;
      if (!latest || latest.at <= startsAt) {
        results.push({ id, name, wpm: 0, accuracy: 0 });
        continue;
      }
      // The time since that report counts too, as it does in the app.
      const typed = Math.min(latest.at, endsAt) - startsAt;
      const wpm = Math.round((latest.wpm * typed) / (endsAt - startsAt));
      results.push({ id, name, wpm, accuracy: latest.accuracy });
    }
    rank(results);
    await this.endRace(room);
  }

  private async handle(socket: WebSocket, room: RoomState, message: ClientMessage) {
    const { id, name } = connection(socket);
    if (message.type === "hello") {
      if (name !== undefined) return;
      socket.serializeAttachment({
        id,
        name: message.name,
        averageWpm: message.averageWpm,
        course: message.course,
      } satisfies Connection);
      return this.announceLobby(room);
    }
    if (message.type === "settings") {
      const { course } = message;
      socket.serializeAttachment({ ...connection(socket), course } satisfies Connection);
      if (this.players()[0]?.id === id) this.announceLobby(room);
      return;
    }
    if (message.type === "start") {
      const players = this.players();
      if (room.race || players[0]?.id !== id || players.length < MIN_RACERS) return;
      const racers = players.map((player) => player.id);
      const startsAt = Date.now() + COUNTDOWN_MS;
      const endsAt = startsAt + raceMs(message.course);
      room.race = { startsAt, endsAt, racers, results: [] };
      this.save(room);
      await this.ctx.storage.setAlarm(endsAt + GRACE_MS);
      const { course, text } = message;
      this.broadcast({ type: "race", course, text, startsInMs: COUNTDOWN_MS, racers });
      return;
    }
    if (message.type === "disband") {
      if (this.players()[0]?.id !== id) return;
      for (const other of this.sockets()) other.close(DISBANDED, "Disbanded");
      await this.ctx.storage.deleteAlarm();
      await this.ctx.storage.deleteAll();
      return;
    }
    // Late messages from a race that just ended are normal, so they are ignored.
    const race = room.race;
    if (!race || name === undefined || !race.racers.includes(id)) return;
    if (race.results.some((result) => result.id === id)) return;
    if (message.type === "progress") {
      const { position, wpm, accuracy } = message;
      const latest = { at: Date.now(), wpm, accuracy };
      socket.serializeAttachment({ ...connection(socket), latest } satisfies Connection);
      this.broadcast({ type: "progress", id, position, wpm }, socket);
      return;
    }
    if (Date.now() < race.startsAt) return;
    race.results.push({ id, name, wpm: message.wpm, accuracy: message.accuracy });
    rank(race.results);
    this.save(room);
    if (this.everyoneFinished(room)) return this.endRace(room);
    this.broadcast({ type: "results", final: false, results: race.results });
  }

  private async leave(socket: WebSocket) {
    if (this.sockets().every((other) => other === socket)) {
      await this.ctx.storage.deleteAlarm();
      await this.ctx.storage.deleteAll();
      return;
    }
    const room = this.load();
    if (!room) return;
    if (this.everyoneFinished(room, socket)) await this.endRace(room, socket);
    else this.announceLobby(room, socket);
  }

  private everyoneFinished({ race }: RoomState, leaving?: WebSocket): boolean {
    if (!race) return false;
    const finished = new Set(race.results.map((result) => result.id));
    return this.players(leaving).every(({ id }) => !race.racers.includes(id) || finished.has(id));
  }

  private async endRace(room: RoomState, leaving?: WebSocket) {
    const results = room.race?.results ?? [];
    delete room.race;
    this.save(room);
    await this.ctx.storage.deleteAlarm();
    this.broadcast({ type: "results", final: true, results }, leaving);
    this.announceLobby(room, leaving);
  }

  private announceLobby(room: RoomState, leaving?: WebSocket) {
    const players = this.players(leaving);
    const connections = this.sockets().map(connection);
    const course = connections.find(({ id }) => id === players[0]?.id)?.course;
    for (const socket of this.sockets()) {
      const { id, name } = connection(socket);
      if (socket === leaving || name === undefined) continue;
      send(socket, {
        type: "lobby",
        code: room.code,
        you: id,
        capacity: CAPACITY,
        racing: room.race !== undefined,
        players,
        course,
      });
    }
  }

  private broadcast(message: ServerMessage, except?: WebSocket) {
    for (const socket of this.sockets()) {
      if (socket !== except && connection(socket).name !== undefined) send(socket, message);
    }
  }

  /** Players in the order they joined, so the host role passes on when the host leaves. */
  private players(except?: WebSocket): Player[] {
    return this.sockets()
      .filter((socket) => socket !== except)
      .map(connection)
      .flatMap(({ id, name, averageWpm = null }) =>
        name === undefined ? [] : [{ id, name, averageWpm }],
      )
      .sort((a, b) => a.id - b.id);
  }

  private sockets(): WebSocket[] {
    return this.ctx.getWebSockets().filter((socket) => socket.readyState === WebSocket.OPEN);
  }

  private load(): RoomState | undefined {
    return this.ctx.storage.kv.get<RoomState>("room");
  }

  private save(room: RoomState) {
    this.ctx.storage.kv.put("room", room);
  }
}

function connection(socket: WebSocket): Connection {
  return socket.deserializeAttachment() as Connection;
}

/** Equal speed and accuracy keep the order in which players finished. */
function rank(results: Result[]) {
  results.sort((a, b) => b.wpm - a.wpm || b.accuracy - a.accuracy);
}

function send(socket: WebSocket, message: ServerMessage) {
  try {
    socket.send(JSON.stringify(message));
  } catch {
    // The connection just dropped; its close event removes the player.
  }
}

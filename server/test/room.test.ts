import { env, exports } from "cloudflare:workers";
import { runDurableObjectAlarm } from "cloudflare:test";
import { expect, it, vi } from "vitest";
import type { ClientMessage, ServerMessage } from "../src/protocol";

let address = 0;

function connect(path: string, headers: Record<string, string> = {}) {
  return exports.default.fetch(
    new Request(`https://typerr.test${path}`, {
      headers: { Upgrade: "websocket", "CF-Connecting-IP": `test-${address++}`, ...headers },
    }),
  );
}

type Reply<T> = Extract<ServerMessage, { type: T }>;

class Client {
  private messages: ServerMessage[] = [];
  closed?: number;

  static async open(path: string, name: string, averageWpm: number | null = null) {
    const { status, webSocket } = await connect(path);
    expect(status).toBe(101);
    const client = new Client(webSocket!);
    client.send({ type: "hello", name, averageWpm });
    return client;
  }

  constructor(readonly socket: WebSocket) {
    socket.accept();
    socket.addEventListener("message", ({ data }) => {
      this.messages.push(JSON.parse(data as string));
    });
    socket.addEventListener("close", ({ code }) => {
      this.closed = code;
    });
  }

  send(message: ClientMessage) {
    this.socket.send(JSON.stringify(message));
  }

  /** Waits for the first message of this type that passes, dropping the ones before it. */
  async next<T extends ServerMessage["type"]>(type: T, accept = (_: Reply<T>) => true) {
    return vi.waitFor(() => {
      const index = this.messages.findIndex((m) => m.type === type && accept(m as Reply<T>));
      if (index < 0) throw new Error(`no ${type} in ${JSON.stringify(this.messages)}`);
      return this.messages.splice(0, index + 1).at(-1) as Reply<T>;
    });
  }

  lobbyOf(count: number) {
    return this.next("lobby", ({ players }) => players.length === count);
  }

  has(type: ServerMessage["type"]) {
    return this.messages.some((message) => message.type === type);
  }
}

const start: ClientMessage = {
  type: "start",
  course: { mode: "words", amount: 10, punctuation: false, numbers: false },
  text: Array(20).fill("word").join(" "),
};

async function lobby(...names: string[]) {
  const host = await Client.open("/v1/rooms", names[0]!, 80);
  const { code } = await host.next("lobby");
  const guests: Client[] = [];
  for (const name of names.slice(1)) guests.push(await Client.open(`/v1/rooms/${code}`, name));
  for (const client of [host, ...guests]) await client.lobbyOf(names.length);
  return { code, host, guests };
}

/** Moves only the clock, so the countdown is over without waiting for it. */
async function afterCountdown(action: () => Promise<void>) {
  const now = Date.now();
  const clock = vi.spyOn(Date, "now").mockImplementation(() => now + 5_000);
  try {
    await action();
  } finally {
    clock.mockRestore();
  }
}

it("creates a lobby that others join by code", async () => {
  const host = await Client.open("/v1/rooms", "Ann", 80);
  const created = await host.next("lobby");
  expect(created.code).toMatch(/^[1-9]\d{5}$/);
  const guest = await Client.open(`/v1/rooms/${created.code}`, "Bob");
  const joined = await guest.next("lobby");
  expect(joined).toEqual({
    type: "lobby",
    code: created.code,
    you: 2,
    capacity: 10,
    racing: false,
    players: [
      { id: 1, name: "Ann", averageWpm: 80 },
      { id: 2, name: "Bob", averageWpm: null },
    ],
  });
  expect((await host.lobbyOf(2)).you).toBe(1);
});

it("runs a race, ranks it by speed, and returns to the lobby", async () => {
  const { host, guests } = await lobby("Ann", "Bob", "Cat");
  const [bob, cat] = guests as [Client, Client];
  host.send(start);
  for (const client of [host, bob, cat]) {
    expect(await client.next("race")).toMatchObject({
      text: (start as { text: string }).text,
      startsInMs: 4_000,
      racers: [1, 2, 3],
    });
  }
  bob.send({ type: "progress", position: 12, wpm: 70 });
  expect(await host.next("progress")).toEqual({ type: "progress", id: 2, position: 12, wpm: 70 });
  expect(bob.has("progress")).toBe(false);

  await afterCountdown(async () => {
    host.send({ type: "finish", wpm: 90, accuracy: 95 });
    expect((await bob.next("results")).results.map(({ name }) => name)).toEqual(["Ann"]);
    host.send({ type: "finish", wpm: 999, accuracy: 100 }); // Only the first one counts.
    bob.send({ type: "finish", wpm: 120, accuracy: 97 });
    const partial = await cat.next("results", ({ results }) => results.length === 2);
    expect(partial.final).toBe(false);
    cat.socket.close(); // The last racer leaving ends the race.
    const { results } = await host.next("results", ({ final }) => final);
    expect(results).toEqual([
      { id: 2, name: "Bob", wpm: 120, accuracy: 97 },
      { id: 1, name: "Ann", wpm: 90, accuracy: 95 },
    ]);
  });
  expect((await host.lobbyOf(2)).racing).toBe(false);
  host.send(start);
  expect((await bob.next("race")).racers).toEqual([1, 2]);
});

it("ends an abandoned race at its time limit", async () => {
  const { code, host, guests } = await lobby("Ann", "Bob");
  host.send(start);
  await guests[0]!.next("race");
  await afterCountdown(async () => {
    host.send({ type: "finish", wpm: 90, accuracy: 95 });
    await host.next("results");
  });
  expect(await runDurableObjectAlarm(env.ROOMS.getByName(code))).toBe(true);
  const { final, results } = await guests[0]!.next("results", ({ final }) => final);
  expect([final, results.length]).toEqual([true, 1]);
});

it("ignores a finish before the countdown ends", async () => {
  const { host, guests } = await lobby("Ann", "Bob");
  host.send(start);
  await guests[0]!.next("race");
  host.send({ type: "finish", wpm: 500, accuracy: 100 });
  host.send({ type: "progress", position: 0, wpm: 0 });
  await guests[0]!.next("progress");
  expect(guests[0]!.has("results")).toBe(false);
});

it("lets only the host start, and only with company", async () => {
  const { host, guests } = await lobby("Ann", "Bob");
  const guest = guests[0]!;
  guest.send(start);
  host.socket.close();
  // Bob is now the host, but alone.
  expect((await guest.lobbyOf(1)).players[0]!.name).toBe("Bob");
  guest.send(start);
  guest.send({ type: "progress", position: 1, wpm: 1 });
  await scheduler.wait(50);
  expect(guest.has("race")).toBe(false);
});

it("refuses missing, full, racing, and non-WebSocket joins", async () => {
  expect((await connect("/v1/rooms/999999")).status).toBe(404);
  expect((await connect("/v1/rooms/12")).status).toBe(404);
  expect((await exports.default.fetch("https://typerr.test/v1/rooms")).status).toBe(426);

  const names = Array.from({ length: 10 }, (_, index) => `player-${index}`);
  const { code, host } = await lobby(...names);
  expect((await connect(`/v1/rooms/${code}`)).status).toBe(403);
  host.send(start);
  await host.next("race");
  expect((await connect(`/v1/rooms/${code}`)).status).toBe(409);
});

it("lets only the host disband, which sends everyone home", async () => {
  const { code, host, guests } = await lobby("Ann", "Bob", "Cat");
  const [bob, cat] = guests as [Client, Client];
  bob.send({ type: "disband" });
  host.send(start);
  await bob.next("race");
  expect([host.closed, cat.closed]).toEqual([undefined, undefined]);
  host.send({ type: "disband" });
  for (const client of [host, bob, cat]) {
    await vi.waitFor(() => expect(client.closed).toBe(4001));
  }
  expect((await connect(`/v1/rooms/${code}`)).status).toBe(404);
});

it("frees the code when the last player leaves", async () => {
  const { code, host, guests } = await lobby("Ann", "Bob");
  host.socket.close();
  await guests[0]!.lobbyOf(1);
  guests[0]!.socket.close();
  await vi.waitFor(async () => {
    expect((await connect(`/v1/rooms/${code}`)).status).toBe(404);
  });
});

it("disconnects clients that send invalid messages", async () => {
  const { host, guests } = await lobby("Ann", "Bob", "Cat", "Dan");
  const invalid = [
    "not json",
    JSON.stringify({ ...start, course: { mode: "words", amount: 7 } }),
    JSON.stringify({ type: "finish", wpm: -1, accuracy: 100 }),
  ];
  for (const [index, message] of invalid.entries()) {
    const guest = guests[index]!;
    guest.socket.send(message);
    await vi.waitFor(() => expect(guest.closed).toBe(1008));
    await host.lobbyOf(3 - index);
  }
});

it("limits connection attempts from one address", async () => {
  const headers = { "CF-Connecting-IP": "guesser" };
  const statuses = [];
  for (let index = 0; index < 21; index++) {
    statuses.push((await connect("/v1/rooms/999999", headers)).status);
  }
  expect(statuses.slice(0, 20).every((status) => status === 404)).toBe(true);
  expect(statuses[20]).toBe(429);
});

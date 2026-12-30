// Messages shared with the app. `src/multiplayer.rs` holds the Rust side; change both together.

export const CAPACITY = 10;
export const MIN_RACERS = 2;
export const COUNTDOWN_MS = 4_000;
/** Every race ends this long after it starts, whatever its course. The app has the same limit. */
export const RACE_SECONDS = 60;
/** WebSocket close code that tells players the host ended the lobby. */
export const DISBANDED = 4001;
/** Longest message a client may send. The race text is about 3 KB. */
export const MAX_MESSAGE = 20_000;

/** Shortest and longest course. Apps offer up to 60 seconds, but 2.4.0 may still ask for 120. */
const LIMITS = { words: [10, 500], time: [1, 120] } as const;

export interface Course {
  mode: "words" | "time";
  amount: number;
  punctuation: boolean;
  numbers: boolean;
}

export type ClientMessage =
  /** `course` is what this player's races use while they are the host. 2.4.0 leaves it out. */
  | { type: "hello"; name: string; averageWpm: number | null; course?: Course }
  /** Replaces the course from `hello`. */
  | { type: "settings"; course: Course }
  | { type: "start"; course: Course; text: string }
  /** Speed and accuracy stand in for a finish that never arrives. */
  | { type: "progress"; position: number; wpm: number; accuracy: number }
  | { type: "finish"; wpm: number; accuracy: number }
  /** The host ends the lobby for everyone. */
  | { type: "disband" };

export interface Player {
  id: number;
  name: string;
  averageWpm: number | null;
}

export interface Result {
  id: number;
  name: string;
  wpm: number;
  accuracy: number;
}

export type ServerMessage =
  /** Sent to each player whenever the lobby changes. `players[0]` is the host. */
  | {
      type: "lobby";
      code: string;
      you: number;
      capacity: number;
      racing: boolean;
      players: Player[];
      /** The host's race settings, left out while the host's app does not send them. */
      course?: Course;
    }
  | { type: "race"; course: Course; text: string; startsInMs: number; racers: number[] }
  | { type: "progress"; id: number; position: number; wpm: number }
  /** Everyone who has finished so far, fastest first. `final` ends the race. */
  | { type: "results"; final: boolean; results: Result[] };

const integer = (value: unknown, max: number): value is number =>
  Number.isInteger(value) && (value as number) >= 0 && (value as number) <= max;

function parseCourse(value: any): Course | null {
  const { mode, amount, punctuation, numbers }: Partial<Course> = value ?? {};
  if (mode !== "words" && mode !== "time") return null;
  const [min, max] = LIMITS[mode];
  if (!integer(amount, max) || amount < min) return null;
  if (typeof punctuation !== "boolean" || typeof numbers !== "boolean") return null;
  return { mode, amount, punctuation, numbers };
}

/** Rebuilds the message from checked fields, or returns null if anything is off. */
export function parse(data: string | ArrayBuffer): ClientMessage | null {
  if (typeof data !== "string" || data.length > MAX_MESSAGE) return null;
  let value: any;
  try {
    value = JSON.parse(data);
  } catch {
    return null;
  }
  switch (value?.type) {
    case "hello": {
      const { name, averageWpm } = value;
      if (typeof name !== "string" || name.trim() === "" || /\p{C}/u.test(name)) return null;
      if ([...name].length > 16) return null;
      if (averageWpm !== null && !integer(averageWpm, 999)) return null;
      if (value.course === undefined) return { type: "hello", name, averageWpm };
      const course = parseCourse(value.course);
      return course && { type: "hello", name, averageWpm, course };
    }
    case "settings": {
      const course = parseCourse(value.course);
      return course && { type: "settings", course };
    }
    case "start": {
      const { text } = value;
      const course = parseCourse(value.course);
      if (!course || typeof text !== "string") return null;
      // Single-spaced printable ASCII, like the app's own generator makes.
      if (!/^[!-~]+(?: [!-~]+)*$/.test(text)) return null;
      if (course.mode === "words" && text.split(" ").length < course.amount) return null;
      return { type: "start", course, text };
    }
    case "progress": {
      const { position, wpm, accuracy } = value;
      if (!integer(position, MAX_MESSAGE) || !integer(wpm, 999)) return null;
      if (!integer(accuracy, 100)) return null;
      return { type: "progress", position, wpm, accuracy };
    }
    case "finish": {
      const { wpm, accuracy } = value;
      if (!integer(wpm, 999) || !integer(accuracy, 100)) return null;
      return { type: "finish", wpm, accuracy };
    }
    case "disband":
      return { type: "disband" };
    default:
      return null;
  }
}

/** How long a race may run. The apps end it themselves and send how far they got. */
export function raceMs({ mode, amount }: Course): number {
  return (mode === "time" ? Math.min(amount, RACE_SECONDS) : RACE_SECONDS) * 1_000;
}

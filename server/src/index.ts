export { Room } from "./room";

/**
 * `GET /v1/rooms` opens a new lobby and `GET /v1/rooms/<code>` joins one. Both must be
 * WebSocket upgrades. A refused connection answers with a plain HTTP status:
 * 403 full, 404 no such lobby, 409 race in progress, 429 too many attempts.
 */
export default {
  async fetch(request, env): Promise<Response> {
    const { pathname } = new URL(request.url);
    if (pathname === "/") return new Response("Typerr multiplayer server\n");
    const match = /^\/v1\/rooms(?:\/(\d{6}))?$/.exec(pathname);
    if (!match) return new Response("Not found", { status: 404 });
    if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
      return new Response("Expected a WebSocket", { status: 426 });
    }
    const address = request.headers.get("CF-Connecting-IP") ?? "unknown";
    const { success } = await env.CONNECTIONS.limit({ key: address });
    if (!success) return new Response("Too many attempts", { status: 429 });

    const open = (action: "create" | "join", code: string) =>
      env.ROOMS.getByName(code).fetch(new Request(`https://room/${action}/${code}`, request));
    if (match[1]) return open("join", match[1]);
    for (let attempt = 0; attempt < 5; attempt++) {
      const response = await open("create", randomCode());
      if (response.status !== 409) return response;
    }
    return new Response("No free lobby code", { status: 503 });
  },
} satisfies ExportedHandler<Env>;

function randomCode(): string {
  const [value = 0] = crypto.getRandomValues(new Uint32Array(1));
  return String(100_000 + (value % 900_000));
}

// The robot's website: serves the control page, keeps the robot's settings,
// passes commands on to the robot over a connection the robot opens, and
// follows Bayern's live matches.
//
// Messages to the robot (one per line of text):
//   link <address>   the control page's address, for the QR code in its eye
//   state <form>     settings, e.g. goals=2&opponent=koln&pages=eyes%2Cscore&volume=10&sound=1
//                    &lights=1&ring=eye&colour=dc052d&bright=100
//   clock <seconds since midnight> <weekday, Monday = 0> <day> <month>
//   weather <form>   e.g. temp=7&code=3&day=1&high=9&low=2&place=M%C3%BCnchen
//   celebrate        play the goal celebration
//   qr               show the QR code for a while
//   play <number>    play a song from the SD card (2 or 3; 1 is the goal anthem)
//   stop             stop the music and the celebration
//   birthday         the birthday song with rainbow, dance and confetti
// From the robot: "hello <version>" after connecting, and "ping" as a heartbeat.

import { DurableObject } from "cloudflare:workers";
import { CLUBS, FEED_URLS, bayernMatch, feedIsDue, followMatch, matchToFollow } from "./live.js";
import {
  DEFAULT_PLACE,
  PAGES,
  RINGS,
  clockLine,
  forecastUrl,
  geocodeUrl,
  placesFound,
  validPlace,
  weatherFrom,
  weatherIsDue,
  weatherLine,
} from "./idle.js";

const DEFAULTS = {
  goals: 0,
  opponent: "borussia-dortmund",
  pages: ["eyes", "score"], // what the eyes show, taking turns: any of PAGES
  ring: "eye", // the base ring's glow: one of RINGS
  colour: "dc052d", // for the rings that have one colour
  bright: 100, // ring brightness, 5..100 %
  place: DEFAULT_PLACE, // for the time and the weather
  volume: 10, // 0..30
  sound: true,
  lights: true,
  follow: true, // follow Bayern's live matches
};

// What "show" meant before the eyes could show several pages.
const OLD_SHOWS = { both: ["eyes", "score"], eyes: ["eyes"], score: ["score"] };
// Songs on the robot's SD card that the page may start (1 is the goal anthem).
const SONGS = [2, 3];
// The robot sends "ping" every 25 s; without one for this long it is offline.
const ONLINE_WITHIN = 70_000;

function stateLine(s) {
  const form = new URLSearchParams({
    goals: s.goals,
    opponent: s.opponent,
    pages: s.pages.join(","),
    volume: s.volume,
    sound: s.sound ? 1 : 0,
    lights: s.lights ? 1 : 0,
    ring: s.ring,
    colour: s.colour,
    bright: s.bright,
  });
  return `state ${form}`;
}

// Takes only valid changes from what the page sent.
function validChanges(input) {
  const changes = {};
  const whole = (value, max) =>
    Number.isInteger(value) && value >= 0 && value <= max ? value : undefined;
  if (whole(input.goals, 99) !== undefined) changes.goals = input.goals;
  if (whole(input.volume, 30) !== undefined) changes.volume = input.volume;
  if (input.opponent === "" || CLUBS.some((c) => c.logo === input.opponent)) {
    changes.opponent = input.opponent;
  }
  if (Array.isArray(input.pages)) {
    const pages = PAGES.filter((page) => input.pages.includes(page));
    if (pages.length > 0) changes.pages = pages;
  }
  if (RINGS.includes(input.ring)) changes.ring = input.ring;
  if (typeof input.colour === "string" && /^#?[0-9a-f]{6}$/i.test(input.colour)) {
    changes.colour = input.colour.replace("#", "").toLowerCase();
  }
  if (Number.isInteger(input.bright) && input.bright >= 5 && input.bright <= 100) {
    changes.bright = input.bright;
  }
  const place = validPlace(input.place);
  if (place) changes.place = place;
  for (const flag of ["sound", "lights", "follow"]) {
    if (typeof input[flag] === "boolean") changes[flag] = input[flag];
  }
  return changes;
}

// After this many wrong codes, logging in is closed to everyone for a while,
// so that the short code cannot simply be tried out.
const WRONG_CODES_ALLOWED = 8;
const LOCKED_FOR = 15 * 60_000;

// One robot: its settings and its connection.
export class Robot extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    // Answer the robot's heartbeat without waking this object up.
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair("ping", "pong"));
  }

  async settings() {
    const { show, ...kept } = (await this.ctx.storage.get("settings")) ?? {};
    const settings = { ...DEFAULTS, ...kept };
    if (!kept.pages && OLD_SHOWS[show]) settings.pages = OLD_SHOWS[show];
    return settings;
  }

  // The weather for the chosen place, fetched again when it is old. Returns
  // undefined if there is none to be had.
  async weather(settings, now = Date.now()) {
    const kept = await this.ctx.storage.get("weather");
    const { place } = settings;
    if (!weatherIsDue(kept, place, now)) return kept.weather;
    try {
      const response = await fetch(forecastUrl(place), { headers: { accept: "application/json" } });
      if (!response.ok) throw new Error(`forecast answered ${response.status}`);
      const weather = weatherFrom(await response.json());
      if (!weather) throw new Error("forecast not understood");
      await this.ctx.storage.put("weather", {
        weather,
        fetchedAt: now,
        latitude: place.latitude,
        longitude: place.longitude,
      });
      return weather;
    } catch (error) {
      console.log("could not read the weather:", error.message);
      // Old weather for the same place is better than none.
      const same = kept?.latitude === place.latitude && kept?.longitude === place.longitude;
      return same ? kept.weather : undefined;
    }
  }

  // Tells the robot the time, and the weather if its eyes show it. The
  // weather is kept up to date for the page even while the robot is away.
  async sendIdle(settings) {
    const online = this.ctx.getWebSockets().length > 0;
    if (online) this.send(clockLine(Date.now(), settings.place.timezone));
    if (settings.pages.includes("weather")) {
      const weather = await this.weather(settings);
      if (weather && online) this.send(weatherLine(weather, settings.place));
    }
  }

  send(line) {
    for (const socket of this.ctx.getWebSockets()) {
      try {
        socket.send(line);
      } catch {
        // The robot has gone; it will reconnect and be sent the state then.
      }
    }
  }

  online() {
    const now = Date.now();
    return this.ctx.getWebSockets().some((socket) => {
      const heartbeat = this.ctx.getWebSocketAutoResponseTimestamp(socket)?.getTime() ?? 0;
      const connected = socket.deserializeAttachment()?.since ?? 0;
      return now - Math.max(heartbeat, connected) < ONLINE_WITHIN;
    });
  }

  // The robot connecting.
  async fetch() {
    for (const old of this.ctx.getWebSockets()) old.close(1000, "replaced");
    const [client, server] = Object.values(new WebSocketPair());
    this.ctx.acceptWebSocket(server);
    server.serializeAttachment({ since: Date.now() });
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(socket, message) {
    if (typeof message === "string" && message.startsWith("hello")) {
      socket.send(`link ${this.env.SITE_URL}/#k=${this.env.PAGE_KEY}`);
      const settings = await this.settings();
      socket.send(stateLine(settings));
      await this.sendIdle(settings);
    }
  }

  webSocketClose(socket, code) {
    try {
      socket.close(code === 1005 || code === 1006 ? 1000 : code);
    } catch {
      // already closed
    }
  }

  // Everything the page shows.
  async state() {
    const watch = await this.ctx.storage.get("watch");
    const settings = await this.settings();
    const kept = await this.ctx.storage.get("weather");
    const samePlace =
      kept?.latitude === settings.place.latitude && kept?.longitude === settings.place.longitude;
    return {
      ...settings,
      weather: samePlace ? kept.weather : null,
      online: this.online(),
      clubs: CLUBS.map(({ logo, name }) => ({ logo, name })),
      match: watch?.match ?? null,
    };
  }

  async change(input) {
    const changes = validChanges(input);
    const settings = { ...(await this.settings()), ...changes };
    await this.ctx.storage.put("settings", settings);
    this.send(stateLine(settings));
    // A new place, or the weather page switched on: tell the robot at once.
    if (changes.place || changes.pages) await this.sendIdle(settings);
    return this.state();
  }

  // A goal entered by hand: one more on the scoreboard, and a party.
  async goal() {
    const settings = await this.settings();
    const state = await this.change({ goals: Math.min(settings.goals + 1, 99) });
    this.send("celebrate");
    return state;
  }

  async celebrate() {
    this.send("celebrate");
  }

  async showQr() {
    this.send("qr");
  }

  async play(track) {
    this.send(`play ${track}`);
  }

  async stop() {
    this.send("stop");
  }

  async birthday() {
    this.send("birthday");
  }

  // Whether logging in is open: false for a while after too many wrong codes.
  async loginOpen(now = Date.now()) {
    const wrong = await this.ctx.storage.get("wrong");
    return !wrong || wrong.count < WRONG_CODES_ALLOWED || now - wrong.since >= LOCKED_FOR;
  }

  async wrongCode(now = Date.now()) {
    const kept = await this.ctx.storage.get("wrong");
    const wrong = kept && now - kept.since < LOCKED_FOR ? kept : { count: 0, since: now };
    await this.ctx.storage.put("wrong", { count: wrong.count + 1, since: wrong.since });
  }

  // Stops this object, so that the next call starts it afresh on the newest
  // code. While the robot stays connected, a deploy alone does not do that:
  // the object would go on running the code it was started with. Called by
  // `npm run deploy`; the robot reconnects by itself.
  async restart() {
    this.ctx.abort("restarting on new code");
  }

  // Called every minute: tell the robot the time and the weather, and follow
  // Bayern's match if there is one.
  async tick() {
    const settings = await this.settings();
    await this.sendIdle(settings);
    if (!settings.follow) return;
    const now = Date.now();
    const watch = (await this.ctx.storage.get("watch")) ?? {};
    if (!feedIsDue(watch, now)) return;

    // Bayern's match in each competition; one that cannot be read is left out.
    const found = await Promise.all(
      FEED_URLS.map(async (feed) => {
        try {
          const response = await fetch(feed, { headers: { accept: "application/json" } });
          if (!response.ok) throw new Error(`answered ${response.status}`);
          return { match: bayernMatch(await response.json()) };
        } catch (error) {
          console.log(`could not read ${feed}:`, error.message);
          return null;
        }
      }),
    );
    // If none could be read, try again next minute during a match, otherwise
    // leave it for later.
    if (found.every((feed) => feed === null)) return;
    const match = matchToFollow(found.map((feed) => feed?.match), now);

    const result = followMatch(match, watch.seen ?? null, now);
    await this.ctx.storage.put("watch", { checkedAt: now, match, seen: result.seen });
    if (result.goals !== undefined) {
      await this.change({ goals: result.goals, opponent: result.opponent });
    }
    if (result.celebrate) this.send("celebrate");
  }
}

function json(data, status = 200) {
  return new Response(JSON.stringify(data), {
    status,
    headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" },
  });
}

function sameText(a, b) {
  if (typeof a !== "string" || typeof b !== "string" || a.length !== b.length) return false;
  let difference = 0;
  for (let i = 0; i < a.length; i++) difference |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return difference === 0;
}

// What a logged-in browser carries in its cookie: derived from the code, so
// the code itself is not stored in the browser, and changing the code logs
// everyone out.
async function sessionToken(env) {
  const bytes = new TextEncoder().encode(`papa-fcb session ${env.PAGE_KEY}`);
  const digest = await crypto.subtle.digest("SHA-256", bytes);
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

function sessionCookie(request, value, maxAge) {
  const secure = new URL(request.url).protocol === "https:" ? "; Secure" : "";
  return `session=${value}; Path=/; HttpOnly; SameSite=Lax; Max-Age=${maxAge}${secure}`;
}

async function loggedIn(request, env) {
  const cookies = request.headers.get("cookie") ?? "";
  const session = cookies
    .split(";")
    .map((part) => part.trim().split("="))
    .find(([name]) => name === "session")?.[1];
  return sameText(session, await sessionToken(env));
}

const YEAR = 365 * 24 * 3600;

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const robot = env.ROBOT.get(env.ROBOT.idFromName("papa"));

    if (url.pathname === "/robot") {
      if (!sameText(url.searchParams.get("key"), env.ROBOT_KEY)) {
        return new Response("wrong key", { status: 403 });
      }
      if (request.headers.get("upgrade")?.toLowerCase() !== "websocket") {
        return new Response("expected a WebSocket", { status: 426 });
      }
      return robot.fetch(request);
    }

    if (url.pathname === "/robot/restart" && request.method === "POST") {
      if (!sameText(url.searchParams.get("key"), env.ROBOT_KEY)) {
        return new Response("wrong key", { status: 403 });
      }
      try {
        await robot.restart();
      } catch {
        // Expected: the object stops before it can answer. If it is still on
        // code from before it could restart itself, nothing happens.
      }
      return new Response("restarted");
    }

    if (url.pathname === "/api/login" && request.method === "POST") {
      let code;
      try {
        code = (await request.json())?.code;
      } catch {
        return json({ error: "not JSON" }, 400);
      }
      if (!(await robot.loginOpen())) return json({ error: "too many wrong codes" }, 429);
      if (!sameText(code, env.PAGE_KEY)) {
        await robot.wrongCode();
        return json({ error: "wrong code" }, 403);
      }
      const response = json({ ok: true });
      response.headers.set("set-cookie", sessionCookie(request, await sessionToken(env), YEAR));
      return response;
    }

    if (url.pathname === "/api/logout" && request.method === "POST") {
      const response = json({ ok: true });
      response.headers.set("set-cookie", sessionCookie(request, "", 0));
      return response;
    }

    if (url.pathname.startsWith("/api/")) {
      if (!(await loggedIn(request, env))) return json({ error: "not logged in" }, 403);
      const action = url.pathname.slice("/api/".length);
      if (request.method === "GET" && action === "state") return json(await robot.state());
      if (request.method !== "POST") return json({ error: "not found" }, 404);
      switch (action) {
        case "set": {
          let input;
          try {
            input = await request.json();
          } catch {
            return json({ error: "not JSON" }, 400);
          }
          return json(await robot.change(input ?? {}));
        }
        case "goal":
          return json(await robot.goal());
        case "celebrate":
          await robot.celebrate();
          return json({ ok: true });
        case "qr":
          await robot.showQr();
          return json({ ok: true });
        case "play": {
          let track;
          try {
            track = (await request.json())?.track;
          } catch {
            return json({ error: "not JSON" }, 400);
          }
          if (!SONGS.includes(track)) return json({ error: "no such song" }, 400);
          await robot.play(track);
          return json({ ok: true });
        }
        case "stop":
          await robot.stop();
          return json({ ok: true });
        case "birthday":
          await robot.birthday();
          return json({ ok: true });
        case "places": {
          let query;
          try {
            query = (await request.json())?.query;
          } catch {
            return json({ error: "not JSON" }, 400);
          }
          if (typeof query !== "string" || query.trim().length < 2 || query.length > 60) {
            return json({ places: [] });
          }
          try {
            const found = await fetch(geocodeUrl(query.trim()), { headers: { accept: "application/json" } });
            if (!found.ok) throw new Error(`search answered ${found.status}`);
            return json({ places: placesFound(await found.json()) });
          } catch (error) {
            console.log("could not search for the place:", error.message);
            return json({ error: "search failed" }, 502);
          }
        }
        default:
          return json({ error: "not found" }, 404);
      }
    }

    // The club logos are only for people who are logged in.
    if (url.pathname.startsWith("/logos/")) {
      if (!(await loggedIn(request, env))) return new Response("not logged in", { status: 403 });
      const logo = await env.ASSETS.fetch(request);
      const response = new Response(logo.body, logo);
      response.headers.set("cache-control", "private, max-age=86400");
      return response;
    }

    // Everything else is the page itself, which contains no logos.
    return env.ASSETS.fetch(request);
  },

  async scheduled(controller, env, ctx) {
    const robot = env.ROBOT.get(env.ROBOT.idFromName("papa"));
    ctx.waitUntil(robot.tick());
  },
};

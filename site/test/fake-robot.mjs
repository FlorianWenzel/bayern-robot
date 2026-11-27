// Checks the running site end to end, playing the part of the robot.
// Start the site first (`npm run dev`), then: node test/fake-robot.mjs
// Reads the keys from .dev.vars.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const site = process.argv[2] ?? "http://localhost:8787";
const vars = Object.fromEntries(
  readFileSync(new URL("../.dev.vars", import.meta.url), "utf8")
    .split("\n")
    .filter((line) => line.includes("="))
    .map((line) => line.split(/=(.*)/s).slice(0, 2)),
);

// The cookie a logged-in browser would carry.
let cookie = "";

const api = async (action, body, withCookie = cookie) => {
  const response = await fetch(`${site}/api/${action}`, {
    method: body === undefined ? "GET" : "POST",
    headers: { cookie: withCookie, "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  return { status: response.status, data: await response.json(), response };
};

// Collects the robot's incoming messages so the test can wait for them.
function connect(key) {
  const socket = new WebSocket(`${site.replace("http", "ws")}/robot?key=${key}`);
  const received = [];
  let waiting = null;
  socket.onmessage = (event) => {
    received.push(event.data);
    waiting?.();
  };
  const next = async (what) => {
    const deadline = Date.now() + 3000;
    while (received.length === 0) {
      if (Date.now() > deadline) throw new Error(`no message while waiting for ${what}`);
      await new Promise((resolve) => {
        waiting = resolve;
        setTimeout(resolve, 100);
      });
    }
    const message = received.shift();
    // The time and the weather also arrive unasked, once a minute: skip them
    // unless they are what the test is waiting for.
    const unasked = /^(clock|weather) /.test(message) && !["clock", "weather"].includes(what);
    return unasked ? next(what) : message;
  };
  const opened = new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = () => reject(new Error("could not connect"));
  });
  return { socket, next, opened, received };
}

// The page and the keys.
const page = await fetch(site);
assert.equal(page.status, 200);
assert.match(await page.text(), /Papas Bayern-Roboter/);

// Nothing but the page itself without logging in - in particular no logos.
const pageText = await (await fetch(site)).text();
assert.doesNotMatch(pageText, /data:image|<img[^>]*\ssrc=|<svg/, "the public page carries no logos");
assert.equal((await api("state")).status, 403);
assert.equal((await fetch(`${site}/logos/bayern-munchen.png`)).status, 403);
assert.equal((await api("state", undefined, "session=wrong")).status, 403);
assert.equal((await api("login", { code: "0000" })).status, 403);

// Logging in.
const login = await api("login", { code: vars.PAGE_KEY });
assert.equal(login.status, 200);
const setCookie = login.response.headers.get("set-cookie");
assert.match(setCookie, /HttpOnly/);
cookie = setCookie.split(";")[0];
assert.ok(!cookie.includes(vars.PAGE_KEY), "the cookie does not contain the code");
for (const logo of ["bayern-munchen", "borussia-dortmund"]) {
  const image = await fetch(`${site}/logos/${logo}.png`, { headers: { cookie } });
  assert.equal(image.status, 200);
  assert.equal(image.headers.get("content-type"), "image/png");
  assert.match(image.headers.get("cache-control"), /private/);
}

await assert.rejects(connect("wrong").opened, "a robot with the wrong key is turned away");

// Start from known settings, with the live feed off so it can't interfere.
const start = {
  goals: 2, opponent: "koln", pages: ["eyes", "score"], volume: 10, sound: true, lights: true,
  ring: "eye", colour: "dc052d", bright: 100, follow: false,
};
assert.equal((await api("set", start)).status, 200);
// Live, the real robot may be connected; this test then takes its place for a moment.
if (!process.argv[2]) assert.equal((await api("state")).data.online, false, "no robot connected yet");

// The robot connects and is told the link and the state.
const robot = connect(vars.ROBOT_KEY);
await robot.opened;
robot.socket.send("hello 1");
// Against the local copy the link is the local address; live, the real one.
const linkBase = process.argv[2] ? site : vars.SITE_URL;
assert.equal(await robot.next("link"), `link ${linkBase}/#k=${vars.PAGE_KEY}`);
const tail = "&ring=eye&colour=dc052d&bright=100";
assert.equal(
  await robot.next("state"),
  `state goals=2&opponent=koln&pages=eyes%2Cscore&volume=10&sound=1&lights=1${tail}`,
);
assert.match(await robot.next("clock"), /^clock \d{1,5} [0-6] \d{1,2} \d{1,2}$/);
assert.equal((await api("state")).data.online, true);

// Heartbeat.
robot.socket.send("ping");
assert.equal(await robot.next("pong"), "pong");

// Changes from the page reach the robot; nonsense is ignored.
let answer = await api("set", { goals: 5, pages: ["score", "nonsense"], volume: 99, opponent: "nobody", sound: false });
assert.equal(answer.data.goals, 5);
assert.equal(answer.data.volume, 10);
assert.equal(answer.data.opponent, "koln");
assert.equal(await robot.next("state"), `state goals=5&opponent=koln&pages=score&volume=10&sound=0&lights=1${tail}`);
assert.match(await robot.next("clock"), /^clock /);

// The ring: only known effects, colours and sensible brightness get through.
answer = await api("set", { ring: "pulse", colour: "#00FF88", bright: 40 });
assert.match(await robot.next("state"), /&ring=pulse&colour=00ff88&bright=40$/);
answer = await api("set", { ring: "disco", colour: "red", bright: 0, pages: [] });
assert.deepEqual([answer.data.ring, answer.data.colour, answer.data.bright], ["pulse", "00ff88", 40]);
assert.deepEqual(answer.data.pages, ["score"]);
await robot.next("state");
await api("set", { ring: "eye", colour: "dc052d", bright: 100 });
await robot.next("state");

// "TOR!" adds a goal and starts the party.
answer = await api("goal", {});
assert.equal(answer.data.goals, 6);
assert.match(await robot.next("state"), /^state goals=6&/);
assert.equal(await robot.next("celebrate"), "celebrate");

await api("celebrate", {});
assert.equal(await robot.next("celebrate"), "celebrate");
await api("qr", {});
assert.equal(await robot.next("qr"), "qr");
await api("play", { track: 3 });
assert.equal(await robot.next("play"), "play 3");
assert.equal((await api("play", { track: 1 })).status, 400, "the goal anthem is not a song to pick");
assert.equal((await api("play", { track: "2" })).status, 400);
await api("birthday", {});
assert.equal(await robot.next("birthday"), "birthday");
await api("stop", {});
assert.equal(await robot.next("stop"), "stop");
assert.equal((await api("nonsense", {})).status, 404);

// The club list matches what the page needs.
const { clubs } = (await api("state")).data;
assert.equal(clubs.length, 21);
assert.ok(clubs.every((club) => club.logo && club.name));
for (const club of clubs) {
  const image = await fetch(`${site}/logos/${club.logo}.png`, { headers: { cookie } });
  assert.equal(image.status, 200, `logo for ${club.name}`);
}

// A second robot connection replaces the first.
const second = connect(vars.ROBOT_KEY);
await second.opened;
await new Promise((resolve) => setTimeout(resolve, 300));
assert.notEqual(robot.socket.readyState, WebSocket.OPEN, "the old connection was closed");
second.socket.send("hello 1");
await second.next("link");
await second.next("state");
await second.next("clock");
second.socket.close();
await new Promise((resolve) => setTimeout(resolve, 500));
if (!process.argv[2]) assert.equal((await api("state")).data.online, false, "offline after the robot leaves");

await api("set", { goals: 0, pages: ["eyes", "score"], sound: true, follow: true });

// Logging out.
const logout = await api("logout", {});
assert.match(logout.response.headers.get("set-cookie"), /Max-Age=0/);
console.log("all checks passed");
process.exit(0);

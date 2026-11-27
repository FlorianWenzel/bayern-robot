// After a deploy: restarts the robot's object on the website so that it runs
// the new code (see restart() in src/index.js). Reads the key from .dev.vars.
import { readFileSync } from "node:fs";

const vars = Object.fromEntries(
  readFileSync(new URL(".dev.vars", import.meta.url), "utf8")
    .split("\n")
    .filter((line) => line.includes("="))
    .map((line) => line.split(/=(.*)/s).slice(0, 2)),
);
// The live address is in wrangler.jsonc (.dev.vars has the local one).
const site = readFileSync(new URL("wrangler.jsonc", import.meta.url), "utf8").match(/"SITE_URL":\s*"([^"]+)"/)[1];
const response = await fetch(`${site}/robot/restart?key=${vars.ROBOT_KEY}`, { method: "POST" });
console.log(`restart: ${response.status} ${await response.text()}`);
if (!response.ok) process.exit(1);

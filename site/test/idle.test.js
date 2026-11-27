import assert from "node:assert/strict";
import { test } from "node:test";
import {
  clockLine,
  placesFound,
  validPlace,
  weatherFrom,
  weatherIsDue,
  weatherLine,
} from "../src/idle.js";

const munich = { name: "München", latitude: 48.137, longitude: 11.575, timezone: "Europe/Berlin" };

test("the clock is told in the place's own time", () => {
  // Saturday 28 November 2026, 06:05:09 UTC: 07:05:09 in Munich, 01:05:09 in New York.
  const now = Date.UTC(2026, 10, 28, 6, 5, 9);
  assert.equal(clockLine(now, "Europe/Berlin"), `clock ${7 * 3600 + 5 * 60 + 9} 5 28 11`);
  assert.equal(clockLine(now, "America/New_York"), `clock ${3600 + 5 * 60 + 9} 5 28 11`);
  // Just after midnight in Munich it is still the day before in New York.
  const late = Date.UTC(2026, 10, 28, 23, 30, 0);
  assert.equal(clockLine(late, "Europe/Berlin"), "clock 1800 6 29 11");
  assert.equal(clockLine(late, "America/New_York"), `clock ${18 * 3600 + 1800} 5 28 11`);
  // Summer time.
  assert.equal(clockLine(Date.UTC(2026, 6, 1, 10, 0, 0), "Europe/Berlin"), "clock 43200 2 1 7");
});

test("only real places are accepted", () => {
  assert.deepEqual(validPlace({ ...munich, extra: 1 }), munich);
  assert.equal(validPlace({ ...munich, latitude: 91 }), undefined);
  assert.equal(validPlace({ ...munich, longitude: "11" }), undefined);
  assert.equal(validPlace({ ...munich, timezone: "Mars/Olympus" }), undefined);
  assert.equal(validPlace({ ...munich, name: " " }), undefined);
  assert.equal(validPlace({ ...munich, name: "x".repeat(41) }), undefined);
  assert.equal(validPlace(null), undefined);
});

test("a search answer becomes a list of places", () => {
  const answer = {
    results: [
      { name: "München", latitude: 48.137, longitude: 11.575, timezone: "Europe/Berlin", admin1: "Bayern", country: "Deutschland" },
      { name: "Nowhere", latitude: 1, longitude: 2 }, // no time zone: unusable
    ],
  };
  assert.deepEqual(placesFound(answer), [{ ...munich, region: "Bayern, Deutschland" }]);
  assert.deepEqual(placesFound({}), []);
});

test("a forecast becomes what the robot needs", () => {
  const answer = {
    current: { temperature_2m: -3.6, weather_code: 71, is_day: 0 },
    daily: { temperature_2m_max: [1.4], temperature_2m_min: [-6.5] },
  };
  const weather = weatherFrom(answer);
  assert.deepEqual(weather, { temperature: -4, code: 71, day: 0, high: 1, low: -6 });
  assert.equal(weatherLine(weather, munich), "weather temp=-4&code=71&day=0&high=1&low=-6&place=M%C3%BCnchen");
  assert.equal(weatherFrom({ current: {} }), undefined);
  assert.equal(weatherFrom(null), undefined);
});

test("the weather is fetched again when old or for another place", () => {
  const kept = { weather: {}, fetchedAt: 1_000_000, latitude: munich.latitude, longitude: munich.longitude };
  assert.equal(weatherIsDue(undefined, munich, 0), true);
  assert.equal(weatherIsDue(kept, munich, 1_000_000 + 14 * 60_000), false);
  assert.equal(weatherIsDue(kept, munich, 1_000_000 + 15 * 60_000), true);
  assert.equal(weatherIsDue(kept, { ...munich, latitude: 50 }, 1_000_001), true);
});

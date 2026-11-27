import assert from "node:assert/strict";
import { test } from "node:test";
import { bayernMatch, feedIsDue, followMatch, matchToFollow } from "../src/live.js";

const MINUTE = 60_000;
const kickoff = Date.parse("2026-11-07T14:30:00Z");

function feed({ finished = false, goals = [], results = [] } = {}) {
  return [
    { matchID: 1, matchDateTimeUTC: "2026-11-07T14:30:00Z", team1: { teamId: 7 }, team2: { teamId: 16 } },
    {
      matchID: 83233,
      matchDateTimeUTC: "2026-11-07T14:30:00Z",
      matchIsFinished: finished,
      team1: { teamId: 81, teamName: "1. FSV Mainz 05" },
      team2: { teamId: 40, teamName: "FC Bayern München" },
      matchResults: results,
      goals,
    },
  ];
}
const goal = (scoreTeam1, scoreTeam2) => ({ scoreTeam1, scoreTeam2 });

test("finds Bayern's match and the score, even with goals out of order", () => {
  const match = bayernMatch(feed({ goals: [goal(0, 2), goal(0, 1), goal(1, 2)] }));
  assert.equal(match.id, 83233);
  assert.equal(match.kickoff, kickoff);
  assert.equal(match.opponentLogo, "mainz-05");
  assert.equal(match.opponentName, "1. FSV Mainz 05");
  assert.equal(match.bayernGoals, 2);
  assert.equal(match.opponentGoals, 1);
  assert.equal(match.finished, false);
});

test("uses the result when the feed lists no goals", () => {
  const match = bayernMatch(feed({ results: [{ pointsTeam1: 0, pointsTeam2: 3 }] }));
  assert.equal(match.bayernGoals, 3);
});

test("no match, no result", () => {
  assert.equal(bayernMatch([]), null);
  assert.equal(bayernMatch(null), null);
  assert.equal(bayernMatch([{ team1: { teamId: 7 }, team2: { teamId: 16 } }]), null);
});

test("an opponent without a logo gets the placeholder", () => {
  const matches = feed();
  matches[1].team1.teamId = 9999;
  assert.equal(bayernMatch(matches).opponentLogo, "");
});

test("a match is put on the scoreboard at kick-off without a party", () => {
  const match = bayernMatch(feed({ goals: [goal(0, 1)] }));
  assert.deepEqual(followMatch(match, null, kickoff - MINUTE), { seen: null, celebrate: false });
  assert.deepEqual(followMatch(match, null, kickoff + 20 * MINUTE), {
    seen: { id: 83233, goals: 1 },
    goals: 1,
    opponent: "mainz-05",
    celebrate: false,
  });
});

test("a new Bayern goal starts the party, an opponent's goal does not", () => {
  const seen = { id: 83233, goals: 1 };
  const now = kickoff + 60 * MINUTE;
  const scored = bayernMatch(feed({ goals: [goal(0, 1), goal(0, 2)] }));
  assert.deepEqual(followMatch(scored, seen, now), {
    seen: { id: 83233, goals: 2 },
    goals: 2,
    opponent: "mainz-05",
    celebrate: true,
  });
  const conceded = bayernMatch(feed({ goals: [goal(0, 1), goal(1, 1)] }));
  assert.deepEqual(followMatch(conceded, seen, now), { seen, celebrate: false });
});

test("a goal taken back lowers the score quietly", () => {
  const match = bayernMatch(feed({ goals: [goal(0, 1)] }));
  const result = followMatch(match, { id: 83233, goals: 2 }, kickoff + 30 * MINUTE);
  assert.equal(result.goals, 1);
  assert.equal(result.celebrate, false);
});

test("a late goal counts even when the match is marked finished in the same look", () => {
  const match = bayernMatch(feed({ finished: true, goals: [goal(0, 3)] }));
  const result = followMatch(match, { id: 83233, goals: 2 }, kickoff + 100 * MINUTE);
  assert.equal(result.celebrate, true);
});

test("old matches are left alone", () => {
  const finished = bayernMatch(feed({ finished: true, goals: [goal(0, 2)] }));
  assert.equal(followMatch(finished, null, kickoff + 110 * MINUTE).goals, undefined);
  const stale = bayernMatch(feed({ goals: [goal(0, 2)] }));
  assert.equal(followMatch(stale, null, kickoff + 24 * 60 * MINUTE).goals, undefined);
});

test("the feed is read every minute around a match and rarely otherwise", () => {
  const match = bayernMatch(feed());
  assert.equal(feedIsDue(undefined, kickoff), true);
  const days = 24 * 60 * MINUTE;
  // Days before: every three hours.
  assert.equal(feedIsDue({ checkedAt: kickoff - 2 * days, match }, kickoff - 2 * days + 60 * MINUTE), false);
  assert.equal(feedIsDue({ checkedAt: kickoff - 2 * days, match }, kickoff - 2 * days + 181 * MINUTE), true);
  // During: every minute.
  assert.equal(feedIsDue({ checkedAt: kickoff + 10 * MINUTE, match }, kickoff + 11 * MINUTE), true);
  assert.equal(feedIsDue({ checkedAt: kickoff + 10 * MINUTE, match }, kickoff + 10 * MINUTE + 20_000), false);
  // A check two hours before kick-off must not sleep through the start.
  assert.equal(feedIsDue({ checkedAt: kickoff - 120 * MINUTE, match }, kickoff - 4 * MINUTE), true);
  // Finished: back to rarely.
  const done = { ...match, finished: true };
  assert.equal(feedIsDue({ checkedAt: kickoff + 100 * MINUTE, match: done }, kickoff + 105 * MINUTE), false);
});

test("of several competitions, the match that is on or next is followed", () => {
  const HOUR = 60 * MINUTE;
  const league = { id: 1, kickoff, finished: true }; // played
  const cup = { id: 2, kickoff: kickoff + 72 * HOUR, finished: false };
  const europe = { id: 3, kickoff: kickoff + 240 * HOUR, finished: false };
  const all = [league, null, europe, cup];
  // Long before any of them: the first to come.
  assert.equal(matchToFollow(all, kickoff - HOUR), league);
  // During and shortly after the league match, even once it is marked finished.
  assert.equal(matchToFollow(all, kickoff + 100 * MINUTE), league);
  // Afterwards: the next one coming, whichever competition it is in.
  assert.equal(matchToFollow(all, kickoff + 4 * HOUR), cup);
  assert.equal(matchToFollow(all, kickoff + 73 * HOUR), cup);
  assert.equal(matchToFollow(all, kickoff + 100 * HOUR), europe);
  // Nothing coming: the last one played.
  assert.equal(matchToFollow(all, kickoff + 400 * HOUR), europe);
  assert.equal(matchToFollow([null, null], kickoff), null);
});

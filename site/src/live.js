// Reading Bayern's matches from a free results feed (openligadb.de):
// Bundesliga, DFB-Pokal and Champions League. Also the list of clubs the
// robot has a logo for. No Cloudflare specifics in
// here, so it can be tested with plain Node.

export const BAYERN_ID = 40;

// Clubs the robot has a logo for: the name the robot knows the logo by, the
// feed's team number and the name shown on the web page. Keep in step with
// the pictures in logos/ (see tools/make_assets.py).
export const CLUBS = [
  { logo: "augsburg", id: 95, name: "FC Augsburg" },
  { logo: "bayer-leverkusen", id: 6, name: "Bayer Leverkusen" },
  { logo: "borussia-dortmund", id: 7, name: "Borussia Dortmund" },
  { logo: "borussia-monchengladbach", id: 87, name: "Borussia Mönchengladbach" },
  { logo: "eintracht-frankfurt", id: 91, name: "Eintracht Frankfurt" },
  { logo: "freiburg", id: 112, name: "SC Freiburg" },
  { logo: "hamburger-sv", id: 100, name: "Hamburger SV" },
  { logo: "hertha-bsc", id: 54, name: "Hertha BSC" },
  { logo: "hoffenheim", id: 175, name: "TSG Hoffenheim" },
  { logo: "koln", id: 65, name: "1. FC Köln" },
  { logo: "mainz-05", id: 81, name: "Mainz 05" },
  { logo: "manchester-united", id: 2556, name: "Manchester United" },
  { logo: "paderborn", id: 31, name: "SC Paderborn" },
  { logo: "rb-leipzig", id: 1635, name: "RB Leipzig" },
  { logo: "real-betis", id: 1804, name: "Real Betis" },
  { logo: "schalke-04", id: 9, name: "Schalke 04" },
  { logo: "slavia-praha", id: 4578, name: "Slavia Prag" },
  { logo: "sv-elversberg", id: 198, name: "SV Elversberg" },
  { logo: "union-berlin", id: 80, name: "Union Berlin" },
  { logo: "vfb-stuttgart", id: 16, name: "VfB Stuttgart" },
  { logo: "werder-bremen", id: 134, name: "Werder Bremen" },
];

// One feed per competition, each listing its current round of matches.
export const FEED_URLS = ["bl1", "dfb", "ucl"].map(
  (competition) => `https://api.openligadb.de/getmatchdata/${competition}`,
);

const MINUTE = 60_000;
// How long after kick-off we keep watching a match the feed has not yet
// marked as finished.
const WATCH_FOR = 180 * MINUTE;

// Picks Bayern's match out of the feed's list for the current matchday.
// Returns null if Bayern don't play.
export function bayernMatch(matches) {
  if (!Array.isArray(matches)) return null;
  const match = matches.find(
    (m) => m?.team1?.teamId === BAYERN_ID || m?.team2?.teamId === BAYERN_ID,
  );
  if (!match) return null;
  const kickoff = Date.parse(match.matchDateTimeUTC);
  if (Number.isNaN(kickoff)) return null;

  const home = match.team1.teamId === BAYERN_ID;
  const opponent = home ? match.team2 : match.team1;
  // Each goal carries the score after it; the goals are not always in
  // order, so the current score is the highest on each side.
  const goals = Array.isArray(match.goals) ? match.goals : [];
  const results = Array.isArray(match.matchResults) ? match.matchResults : [];
  const highest = (goalField, resultField) =>
    Math.max(
      0,
      ...goals.map((g) => Number(g[goalField]) || 0),
      ...results.map((r) => Number(r[resultField]) || 0),
    );
  const team1 = highest("scoreTeam1", "pointsTeam1");
  const team2 = highest("scoreTeam2", "pointsTeam2");

  return {
    id: match.matchID,
    kickoff,
    finished: Boolean(match.matchIsFinished),
    opponentId: opponent.teamId,
    opponentName: opponent.teamName,
    opponentLogo: CLUBS.find((c) => c.id === opponent.teamId)?.logo ?? "",
    bayernGoals: home ? team1 : team2,
    opponentGoals: home ? team2 : team1,
  };
}

// Of Bayern's matches in the different competitions (each as returned by
// bayernMatch, or null), the one to follow now: a match that has kicked off
// and is still being watched, else the next one coming, else the last one
// played. Returns null if there is none.
export function matchToFollow(matches, now) {
  const known = matches.filter(Boolean);
  const earliest = (list) => list.reduce((a, b) => (b.kickoff < a.kickoff ? b : a), list[0]);
  const latest = (list) => list.reduce((a, b) => (b.kickoff > a.kickoff ? b : a), list[0]);
  const underway = known.filter((m) => m.kickoff <= now && now - m.kickoff < WATCH_FOR);
  if (underway.length > 0) return latest(underway);
  const coming = known.filter((m) => m.kickoff > now);
  if (coming.length > 0) return earliest(coming);
  return known.length > 0 ? latest(known) : null;
}

// Whether the feed should be read now. `watch` is what we remember:
// { checkedAt, match } with the match as returned by bayernMatch.
export function feedIsDue(watch, now) {
  if (!watch?.checkedAt) return true;
  const sinceCheck = now - watch.checkedAt;
  const match = watch.match;
  if (match && !match.finished) {
    const untilKickoff = match.kickoff - now;
    // Around and during the match: every minute.
    if (untilKickoff <= 5 * MINUTE && untilKickoff > -WATCH_FOR) {
      return sinceCheck >= 50_000;
    }
    // Never sleep past a kick-off.
    if (untilKickoff > 0 && untilKickoff < 3 * 60 * MINUTE) {
      return sinceCheck >= 30 * MINUTE;
    }
  }
  return sinceCheck >= 3 * 60 * MINUTE;
}

// Decides what a fresh look at the feed means for the robot.
//   match: Bayern's match from the feed (or null)
//   seen:  what we remembered about the match last time ({ id, goals }) or null
// Returns { seen, goals?, opponent?, celebrate }: `goals`/`opponent` are set
// when the scoreboard has to change.
export function followMatch(match, seen, now) {
  const idle = { seen, celebrate: false };
  if (!match) return idle;
  const underway = now >= match.kickoff && now - match.kickoff < WATCH_FOR;
  const watchedIt = seen?.id === match.id;
  if (!underway || (match.finished && !watchedIt)) return idle;

  if (!watchedIt) {
    // First look at this match: put it on the scoreboard, no cheering for
    // goals we were not there for.
    return {
      seen: { id: match.id, goals: match.bayernGoals },
      goals: match.bayernGoals,
      opponent: match.opponentLogo,
      celebrate: false,
    };
  }
  if (match.bayernGoals === seen.goals) return idle;
  return {
    seen: { id: match.id, goals: match.bayernGoals },
    goals: match.bayernGoals,
    opponent: match.opponentLogo,
    // A goal taken back (video referee) lowers the score without a party.
    celebrate: match.bayernGoals > seen.goals,
  };
}

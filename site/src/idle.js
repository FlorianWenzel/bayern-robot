// What the robot shows while nothing is going on: the time and the weather
// for a place chosen on the page. The robot has no clock of its own, so the
// website tells it the time once a minute.

export const PAGES = ["eyes", "score", "clock", "weather"];
export const RINGS = ["eye", "rainbow", "pulse", "steady", "chase", "sparkle"];

export const DEFAULT_PLACE = {
  name: "München",
  latitude: 48.137,
  longitude: 11.575,
  timezone: "Europe/Berlin",
};

// Weather is fetched again after this long.
const WEATHER_EVERY = 15 * 60_000;

export function validTimezone(timezone) {
  if (typeof timezone !== "string" || timezone.length > 60) return false;
  try {
    new Intl.DateTimeFormat("en", { timeZone: timezone });
    return true;
  } catch {
    return false;
  }
}

// A place as the page sends it back after a search; undefined if it is not one.
export function validPlace(input) {
  if (!input || typeof input !== "object") return undefined;
  const { name, latitude, longitude, timezone } = input;
  const number = (value, limit) =>
    typeof value === "number" && Number.isFinite(value) && Math.abs(value) <= limit;
  if (typeof name !== "string" || name.trim() === "" || name.length > 40) return undefined;
  if (!number(latitude, 90) || !number(longitude, 180)) return undefined;
  if (!validTimezone(timezone)) return undefined;
  return { name: name.trim(), latitude, longitude, timezone };
}

// "clock <seconds since midnight> <weekday, Monday = 0> <day> <month>", all
// in the place's own time.
export function clockLine(now, timezone) {
  const parts = Object.fromEntries(
    new Intl.DateTimeFormat("en-GB", {
      timeZone: timezone,
      hourCycle: "h23",
      weekday: "short",
      day: "numeric",
      month: "numeric",
      hour: "numeric",
      minute: "numeric",
      second: "numeric",
    })
      .formatToParts(new Date(now))
      .map((part) => [part.type, part.value]),
  );
  const seconds = Number(parts.hour) * 3600 + Number(parts.minute) * 60 + Number(parts.second);
  const weekday = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].indexOf(parts.weekday);
  return `clock ${seconds} ${weekday} ${Number(parts.day)} ${Number(parts.month)}`;
}

export function geocodeUrl(query) {
  const search = new URLSearchParams({ name: query, count: 6, language: "de", format: "json" });
  return `https://geocoding-api.open-meteo.com/v1/search?${search}`;
}

// The places a search found, in the shape the page shows and sends back.
export function placesFound(answer) {
  return (answer?.results ?? [])
    .map((result) => ({
      ...validPlace({
        name: String(result.name ?? "").slice(0, 40),
        latitude: result.latitude,
        longitude: result.longitude,
        timezone: result.timezone,
      }),
      region: [result.admin1, result.country].filter(Boolean).join(", "),
    }))
    .filter((place) => place.name);
}

export function forecastUrl(place) {
  const search = new URLSearchParams({
    latitude: place.latitude,
    longitude: place.longitude,
    current: "temperature_2m,weather_code,is_day",
    daily: "temperature_2m_max,temperature_2m_min",
    timezone: "auto",
    forecast_days: 1,
  });
  return `https://api.open-meteo.com/v1/forecast?${search}`;
}

// What the robot and the page need from a forecast; undefined if the answer
// is not usable.
export function weatherFrom(answer) {
  const whole = (value) => (typeof value === "number" && Number.isFinite(value) ? Math.round(value) : undefined);
  const weather = {
    temperature: whole(answer?.current?.temperature_2m),
    code: whole(answer?.current?.weather_code),
    day: answer?.current?.is_day === 0 ? 0 : 1,
    high: whole(answer?.daily?.temperature_2m_max?.[0]),
    low: whole(answer?.daily?.temperature_2m_min?.[0]),
  };
  if (weather.temperature === undefined || weather.code === undefined) return undefined;
  weather.high ??= weather.temperature;
  weather.low ??= weather.temperature;
  return weather;
}

// "weather temp=7&code=3&day=1&high=9&low=2&place=M%C3%BCnchen"
export function weatherLine(weather, place) {
  const form = new URLSearchParams({
    temp: weather.temperature,
    code: weather.code,
    day: weather.day,
    high: weather.high,
    low: weather.low,
    place: place.name,
  });
  return `weather ${form}`;
}

// True if the weather should be fetched now: never fetched, too old, or for
// another place.
export function weatherIsDue(kept, place, now) {
  if (!kept?.weather) return true;
  if (kept.latitude !== place.latitude || kept.longitude !== place.longitude) return true;
  return now - kept.fetchedAt >= WEATHER_EVERY;
}

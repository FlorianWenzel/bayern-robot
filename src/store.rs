//! What the robot remembers while switched off: the Wi-Fi it belongs to and
//! how it is set up. Kept as one small record in flash memory; this file
//! only packs and unpacks that record, so it can be tested on a computer.

use alloc::string::String;

/// The pages the eyes can show when nothing special is going on. Settings
/// hold any combination of them; with several, they take turns.
pub const PAGE_EYES: u8 = 1;
pub const PAGE_SCORE: u8 = 2;
pub const PAGE_CLOCK: u8 = 4;
pub const PAGE_WEATHER: u8 = 8;
pub const PAGES: [(&str, u8); 4] = [
    ("eyes", PAGE_EYES),
    ("score", PAGE_SCORE),
    ("clock", PAGE_CLOCK),
    ("weather", PAGE_WEATHER),
];
const ALL_PAGES: u8 = PAGE_EYES | PAGE_SCORE | PAGE_CLOCK | PAGE_WEATHER;

/// The pages named in a comma-separated list such as "eyes,clock"; None if
/// it names none.
pub fn pages_from_names(names: &str) -> Option<u8> {
    let pages = names
        .split(',')
        .filter_map(|name| PAGES.iter().find(|(page, _)| *page == name.trim()))
        .fold(0, |pages, (_, bit)| pages | bit);
    (pages != 0).then_some(pages)
}

/// How the ring of lights in the base glows while nothing is going on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ring {
    /// A restless red robot eye with a white pupil.
    Eye,
    /// A rainbow turning round the ring.
    Rainbow,
    /// The whole ring breathing in one colour.
    Pulse,
    /// The whole ring lit in one colour.
    Steady,
    /// A point of light with a tail running round the ring.
    Chase,
    /// Sparkles coming and going.
    Sparkle,
}

const RINGS: [(&str, Ring); 6] = [
    ("eye", Ring::Eye),
    ("rainbow", Ring::Rainbow),
    ("pulse", Ring::Pulse),
    ("steady", Ring::Steady),
    ("chase", Ring::Chase),
    ("sparkle", Ring::Sparkle),
];

impl Ring {
    pub fn from_name(name: &str) -> Option<Self> {
        RINGS.iter().find(|(ring, _)| *ring == name).map(|(_, ring)| *ring)
    }
}

/// Everything that can be changed from the web page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    /// Bayern's goals on the scoreboard.
    pub goals: u8,
    /// The opponent, as a position in the list of club logos, or NO_CLUB.
    pub opponent: u8,
    /// What the eyes show: any of the PAGE_ bits, never none.
    pub pages: u8,
    /// Loudness of the tune, 0..=30.
    pub volume: u8,
    pub sound: bool,
    pub lights: bool,
    pub ring: Ring,
    /// Red, green, blue: for the rings that glow in one colour.
    pub colour: [u8; 3],
    /// Brightness of the ring, MIN_BRIGHTNESS..=100 per cent.
    pub brightness: u8,
}

/// "Opponent" value for a club the robot has no logo for.
pub const NO_CLUB: u8 = 255;
pub const MAX_VOLUME: u8 = 30;
pub const MAX_GOALS: u8 = 99;
pub const MIN_BRIGHTNESS: u8 = 5;
/// The club's red.
pub const DEFAULT_COLOUR: [u8; 3] = [0xDC, 0x05, 0x2D];

impl Settings {
    pub const fn new(opponent: u8) -> Self {
        Self {
            goals: 0,
            opponent,
            pages: PAGE_EYES | PAGE_SCORE,
            volume: 10,
            sound: true,
            lights: true,
            ring: Ring::Eye,
            colour: DEFAULT_COLOUR,
            brightness: 100,
        }
    }
}

/// The Wi-Fi network the robot joins.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Wifi {
    pub name: String,
    pub password: String,
    /// Newly entered: the robot has not been online with it yet. The first
    /// time it is, it plays the birthday song.
    pub fresh: bool,
}

pub const MAX_WIFI_NAME: usize = 32;
pub const MAX_WIFI_PASSWORD: usize = 64;

/// Size of the record in flash.
pub const RECORD_LEN: usize = 128;
const MARKER: &[u8; 4] = b"FCB1";
const NAME_AT: usize = 5;
const PASSWORD_AT: usize = NAME_AT + MAX_WIFI_NAME + 1;
/// Goals, opponent, what the eyes showed before there were pages (0 = both,
/// 1 = eyes, 2 = score), volume, sound and lights.
const SETTINGS_AT: usize = PASSWORD_AT + MAX_WIFI_PASSWORD;
const FRESH_AT: usize = SETTINGS_AT + 5;
/// Added later: 1 if the six bytes after it are in use, then pages, ring,
/// red, green, blue, brightness. A record from before has zeros here.
const MORE_AT: usize = FRESH_AT + 1;
const CHECK_AT: usize = RECORD_LEN - 1;

fn check_byte(record: &[u8; RECORD_LEN]) -> u8 {
    record[..CHECK_AT].iter().fold(0x5A, |sum, &b| sum.wrapping_mul(31).wrapping_add(b))
}

/// Packs the record. `wifi` is None while the robot has not been set up.
/// Fails if the Wi-Fi name or password is too long.
pub fn pack(wifi: Option<&Wifi>, settings: &Settings) -> Option<[u8; RECORD_LEN]> {
    let mut record = [0u8; RECORD_LEN];
    record[..4].copy_from_slice(MARKER);
    if let Some(wifi) = wifi {
        let (name, password) = (wifi.name.as_bytes(), wifi.password.as_bytes());
        if name.is_empty() || name.len() > MAX_WIFI_NAME || password.len() > MAX_WIFI_PASSWORD {
            return None;
        }
        record[4] = name.len() as u8;
        record[NAME_AT..NAME_AT + name.len()].copy_from_slice(name);
        record[PASSWORD_AT - 1] = password.len() as u8;
        record[PASSWORD_AT..PASSWORD_AT + password.len()].copy_from_slice(password);
        record[FRESH_AT] = wifi.fresh as u8;
    }
    record[SETTINGS_AT..SETTINGS_AT + 5].copy_from_slice(&[
        settings.goals,
        settings.opponent,
        0,
        settings.volume,
        settings.sound as u8 | (settings.lights as u8) << 1,
    ]);
    let ring = RINGS.iter().position(|(_, ring)| *ring == settings.ring).unwrap_or(0);
    let [red, green, blue] = settings.colour;
    record[MORE_AT..MORE_AT + 7].copy_from_slice(&[
        1,
        settings.pages,
        ring as u8,
        red,
        green,
        blue,
        settings.brightness,
    ]);
    record[CHECK_AT] = check_byte(&record);
    Some(record)
}

/// Unpacks the record. None if the flash holds no valid record (first start,
/// or damaged); then the robot starts from scratch.
pub fn unpack(record: &[u8; RECORD_LEN], clubs: u8) -> Option<(Option<Wifi>, Settings)> {
    if &record[..4] != MARKER || record[CHECK_AT] != check_byte(record) {
        return None;
    }
    let name_len = record[4] as usize;
    let password_len = record[PASSWORD_AT - 1] as usize;
    if name_len > MAX_WIFI_NAME || password_len > MAX_WIFI_PASSWORD {
        return None;
    }
    let text = |bytes: &[u8]| core::str::from_utf8(bytes).ok().map(String::from);
    let wifi = if name_len == 0 {
        None
    } else {
        Some(Wifi {
            name: text(&record[NAME_AT..NAME_AT + name_len])?,
            password: text(&record[PASSWORD_AT..PASSWORD_AT + password_len])?,
            fresh: record[FRESH_AT] != 0,
        })
    };
    let [goals, opponent, old_show, volume, flags] = record[SETTINGS_AT..SETTINGS_AT + 5] else {
        return None;
    };
    let [more, pages, ring, red, green, blue, brightness] = record[MORE_AT..MORE_AT + 7] else {
        return None;
    };
    let defaults = Settings::new(0);
    let mut settings = Settings {
        goals: goals.min(MAX_GOALS),
        opponent: if opponent < clubs { opponent } else { NO_CLUB },
        pages: match old_show {
            1 => PAGE_EYES,
            2 => PAGE_SCORE,
            _ => defaults.pages,
        },
        volume: volume.min(MAX_VOLUME),
        sound: flags & 1 != 0,
        lights: flags & 2 != 0,
        ..defaults
    };
    if more == 1 {
        if pages & ALL_PAGES != 0 {
            settings.pages = pages & ALL_PAGES;
        }
        settings.ring = RINGS.get(ring as usize).map_or(defaults.ring, |(_, ring)| *ring);
        settings.colour = [red, green, blue];
        settings.brightness = brightness.clamp(MIN_BRIGHTNESS, 100);
    }
    Some((wifi, settings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_a_round_trip() {
        let wifi = Wifi {
            name: "FRITZ!Box 7590 ÄÖ".into(),
            password: "geheim 123".into(),
            fresh: true,
        };
        let settings = Settings {
            goals: 7,
            opponent: 3,
            pages: PAGE_SCORE | PAGE_WEATHER,
            volume: 22,
            sound: false,
            lights: true,
            ring: Ring::Chase,
            colour: [1, 2, 3],
            brightness: 40,
        };
        let record = pack(Some(&wifi), &settings).unwrap();
        assert_eq!(unpack(&record, 18), Some((Some(wifi.clone()), settings)));

        let joined = Wifi { fresh: false, ..wifi };
        let record = pack(Some(&joined), &settings).unwrap();
        assert_eq!(unpack(&record, 18), Some((Some(joined), settings)));

        let record = pack(None, &settings).unwrap();
        assert_eq!(unpack(&record, 18), Some((None, settings)));
    }

    #[test]
    fn longest_name_and_password_fit() {
        let wifi = Wifi { name: "n".repeat(32), password: "p".repeat(64), fresh: false };
        let record = pack(Some(&wifi), &Settings::new(0)).unwrap();
        assert_eq!(unpack(&record, 18).unwrap().0, Some(wifi));
        let long = Wifi { name: "n".repeat(33), password: String::new(), fresh: false };
        assert_eq!(pack(Some(&long), &Settings::new(0)), None);
    }

    #[test]
    fn rejects_empty_or_damaged_flash() {
        assert_eq!(unpack(&[0xFF; RECORD_LEN], 18), None);
        let mut record = pack(None, &Settings::new(0)).unwrap();
        record[SETTINGS_AT] ^= 1;
        assert_eq!(unpack(&record, 18), None);
    }

    #[test]
    fn out_of_range_values_fall_back() {
        let settings = Settings { opponent: 17, brightness: 0, ..Settings::new(0) };
        let record = pack(None, &settings).unwrap();
        let unpacked = unpack(&record, 10).unwrap().1;
        assert_eq!(unpacked.opponent, NO_CLUB);
        assert_eq!(unpacked.brightness, MIN_BRIGHTNESS);
    }

    /// A record written before the eyes had pages and the ring had effects.
    #[test]
    fn reads_a_record_from_before() {
        let mut record = pack(None, &Settings::new(4)).unwrap();
        record[SETTINGS_AT + 2] = 2; // "score only"
        record[MORE_AT..MORE_AT + 7].fill(0);
        record[CHECK_AT] = check_byte(&record);
        let settings = unpack(&record, 18).unwrap().1;
        assert_eq!(settings, Settings { pages: PAGE_SCORE, ..Settings::new(4) });
    }

    #[test]
    fn pages_are_read_from_their_names() {
        assert_eq!(pages_from_names("eyes,clock"), Some(PAGE_EYES | PAGE_CLOCK));
        assert_eq!(pages_from_names("weather"), Some(PAGE_WEATHER));
        assert_eq!(pages_from_names("nonsense,"), None);
        assert_eq!(pages_from_names(""), None);
        assert_eq!(Ring::from_name("sparkle"), Some(Ring::Sparkle));
        assert_eq!(Ring::from_name("disco"), None);
    }
}

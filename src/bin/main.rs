#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![deny(clippy::large_stack_frames)]

extern crate alloc;

use alloc::format;
use core::cell::Cell;
use core::convert::Infallible;

use embassy_executor::Spawner;
use embassy_time::{Duration, Instant, Timer};
use embedded_graphics::mono_font::MonoTextStyle;
use embedded_graphics::mono_font::iso_8859_1::FONT_10X20;

use embedded_graphics::pixelcolor::Rgb565;
use embedded_graphics::pixelcolor::raw::RawU16;
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::{Circle, Line, PrimitiveStyle, Rectangle, Triangle};
use embedded_graphics::text::{Alignment, Text};
use embedded_hal::digital::{ErrorType, OutputPin};
use embedded_hal_bus::spi::ExclusiveDevice;
use esp_backtrace as _;
use esp_hal::clock::CpuClock;
use esp_hal::delay::Delay;
use esp_hal::gpio::{DriveMode, Level, Output, OutputConfig};
use esp_hal::ledc::channel::{self, ChannelHW, ChannelIFace};
use esp_hal::ledc::timer::{self, TimerIFace};
use esp_hal::ledc::{LSGlobalClkSource, Ledc, LowSpeed};
use esp_hal::rmt::Rmt;
use esp_hal::spi::Mode;
use esp_hal::spi::master::{Config as SpiConfig, Spi};
use esp_hal::time::Rate;
use esp_hal::timer::timg::TimerGroup;
use esp_hal::uart::{Config as UartConfig, Uart};
use esp_hal_smartled::{RmtSmartLeds, WS2812_TIMING, buffer_size, color_order};
use log::info;
use mipidsi::Builder;
use mipidsi::interface::SpiInterface;
use mipidsi::models::GC9A01;
use mipidsi::options::{ColorInversion, ColorOrder};
use qrcodegen_no_heap::{QrCode, QrCodeEcc, Version};
use robot::digits::{GLYPH_HEIGHT, GLYPHS};
use robot::logos::{LOGO_SIZE, LOGOS, PLACEHOLDER};
use robot::net::{self, Event};
use robot::store::{self, Ring, Settings};
use smart_leds::hsv::{Hsv, hsv2rgb};
use smart_leds::{RGB8, SmartLedsWrite, brightness, gamma};

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

/// Servo signal: 50 Hz, pulse width sets the angle.
const SERVO_PERIOD_US: u32 = 20_000;
const SERVO_MIN_US: u32 = 600; // ~0 degrees; each tenth of a degree adds 1 microsecond
const DUTY_BITS: u32 = 14;

/// LED ring on GPIO5 (the big ring in the base).
const NUM_LEDS: usize = 16;
/// 0..=255. Kept low so ring, servo and speaker stay within USB power.
const LED_BRIGHTNESS: u8 = 80;

/// One animation frame = one servo PWM period.
const FRAME_MS: u64 = 20;

/// The celebration tune (track 1 on the SD card): Bayern's goal anthem.
/// Measured from the file: 170.2 beats a minute, every second beat a strong
/// one, the first strong beat 595 ms into the file.
const BEAT_US: u32 = 352_530;
/// How long the celebration lasts: the anthem, without its fade-out.
const TUNE_MS: u32 = 36_500;
/// Time between sending "play" and tune time 0. Tune time 0 is two beats
/// before the first strong beat, which puts it 110 ms before the file
/// starts; the MP3 module takes about 150 ms to start playing. Raise this
/// if lights and arms run ahead of the music, lower it if they lag.
const AUDIO_DELAY_MS: u32 = 40;
/// The beat on which the bass comes in, about 3 seconds into the file, after
/// the short intro. The arms only start waving here.
const DROP_BEAT: u32 = 9;
/// The arms set off this long before a beat, so they arrive on it.
const ARM_LEAD_MS: u32 = 110;

/// Which beat of the tune a moment falls in, and how far into that beat (ms).
/// Even beats are the strong ones.
fn beat_at(tune_ms: u32) -> (u32, u32) {
    let us = tune_ms * 1000;
    (us / BEAT_US, us % BEAT_US / 1000)
}
/// The other songs on the SD card, played from the web page.
const LAST_TRACK: u8 = 3;
/// The birthday song ("Wie schön, dass du geboren bist"): played once, with
/// a rainbow round the base and a dance, when the robot is first online
/// after someone has entered Wi-Fi details.
const BIRTHDAY_TRACK: u8 = 3;
const BIRTHDAY_MS: u32 = 163_000;
/// Measured from the file: 127.1 beats a minute, the beats falling 398 ms
/// into the file and every 472 ms after.
const BIRTHDAY_BEAT_US: u64 = 472_070;
/// Time between sending "play" and a beat of the song: one beat less the
/// 398 ms above, plus about 150 ms for the MP3 module to start. Raise it if
/// the arms run ahead of the music, lower it if they lag.
const BIRTHDAY_DELAY_MS: u32 = 224;

/// Where the two arms should be `ms` after the birthday song was started
/// (None = not playing): one up and one low, swapping on every beat, and
/// both down again for the last few seconds.
fn birthday_arm_targets(ms: Option<u32>) -> Option<(i32, i32)> {
    let ms = ms?;
    if ms + 5000 > BIRTHDAY_MS {
        return Some((DOWN, DOWN));
    }
    let t = (ms + ARM_LEAD_MS).checked_sub(BIRTHDAY_DELAY_MS)?;
    let beat = t as u64 * 1000 / BIRTHDAY_BEAT_US;
    Some(if beat % 2 == 0 { (UP, LOW) } else { (LOW, UP) })
}

/// With several pages chosen for the eyes, how long they look around before
/// the next page has its turn (see PAGE_MS for the others).
const LOOK_AROUND_MS: u64 = 18_000;
/// How long the QR code for the control page stays in the eyes.
const QR_MS: u64 = 30_000;

const BAYERN: &str = "bayern-munchen";
/// The opponent's goals are never shown: on this scoreboard they always have 0.
const OPPONENT_GOALS_SHOWN: u32 = 0;

/// Arm positions: how far the arms are raised, in tenths of a degree, from
/// hanging straight down (0) forwards and up (straight up would be 1800).
/// The arms are mounted pointing down with the servos at the DOWN end of
/// their travel (see src/bin/servo_test.rs).
const DOWN: i32 = 0;
/// As high as the arms go: a little above level. Any higher and the hands
/// hit the head, which is wider than the body.
const UP: i32 = 1100;
/// The other end of the wave: forwards and well down.
const LOW: i32 = 400;

/// The servo angles (tenths of a degree) that raise the arms this far. The
/// two servos are mounted mirrored, so they turn opposite ways.
fn servo_angles(raised: i32) -> (i32, i32) {
    (1700 - raised, 100 + raised)
}
/// Fastest the arm may move, in tenths of a degree per frame (450 degrees/s).
const ARM_SPEED: i32 = 90;

/// Converts a servo angle in tenths of a degree to an LEDC duty value.
fn angle_to_duty(angle_tenths: i32) -> u32 {
    let pulse_us = SERVO_MIN_US + angle_tenths.clamp(0, 1800) as u32;
    pulse_us * (1 << DUTY_BITS) / SERVO_PERIOD_US
}

/// Where the two arms should be at a given moment of the tune (None = no
/// tune): hanging down through the intro, then one up and one low, swapping
/// on every beat, and both down again at the end.
fn arm_targets(tune_ms: Option<u32>) -> (i32, i32) {
    match tune_ms {
        Some(t) if t + 1500 < TUNE_MS => {
            let (beat, _) = beat_at(t + ARM_LEAD_MS);
            if beat + 1 < DROP_BEAT {
                (DOWN, DOWN)
            } else if beat < DROP_BEAT {
                (LOW, LOW) // getting ready, one beat before
            } else if beat % 2 == 0 {
                (UP, LOW)
            } else {
                (LOW, UP)
            }
        }
        _ => (DOWN, DOWN),
    }
}

/// Brightness that starts at 255 and falls to 0 over `duration` ms.
fn fade_out(elapsed: u32, duration: u32) -> u8 {
    if elapsed >= duration {
        0
    } else {
        (255 - elapsed * 255 / duration) as u8
    }
}

/// Red at `red` brightness, whitened by `white`.
fn red_white(red: u8, white: u8) -> RGB8 {
    RGB8::new(red.max(white), white, white)
}

/// Chip-select for the two eye displays. They share every other wire, so
/// whichever displays are selected here receive whatever is drawn: both for
/// a normal look or blink, one for a wink.
struct EyeSelect<'a> {
    left: Output<'a>,
    right: Output<'a>,
    which: &'a Cell<u8>,
}

const LEFT_EYE: u8 = 1;
const RIGHT_EYE: u8 = 2;
const BOTH_EYES: u8 = LEFT_EYE | RIGHT_EYE;

impl ErrorType for EyeSelect<'_> {
    type Error = Infallible;
}

impl OutputPin for EyeSelect<'_> {
    fn set_low(&mut self) -> Result<(), Infallible> {
        if self.which.get() & LEFT_EYE != 0 {
            self.left.set_low();
        }
        if self.which.get() & RIGHT_EYE != 0 {
            self.right.set_low();
        }
        Ok(())
    }

    fn set_high(&mut self) -> Result<(), Infallible> {
        self.left.set_high();
        self.right.set_high();
        Ok(())
    }
}

const EYE_CENTRE: Point = Point::new(120, 120);
const SCREEN: Rectangle = Rectangle::new(Point::zero(), Size::new(240, 240));
const EYE_WHITE: Rgb565 = Rgb565::WHITE;
const CLUB_RED: Rgb565 = Rgb565::new(27, 2, 3);
const EYE_OUTLINE: Rgb565 = Rgb565::new(17, 1, 1); // dark red rim of the iris
const EYE_LID: Rgb565 = CLUB_RED;

const IRIS_R: i32 = 64;
const PUPIL_R: i32 = 30;

/// Colour of one pixel of the open eye: a white eyeball with a red iris,
/// black pupil and a white glint.
fn eye_pixel(pixel: Point, gaze: Point) -> Rgb565 {
    let d = pixel - EYE_CENTRE - gaze;
    let r2 = d.x * d.x + d.y * d.y;
    let glint = d - Point::new(-14, -14);
    if r2 > IRIS_R * IRIS_R {
        EYE_WHITE
    } else if r2 > (IRIS_R - 4) * (IRIS_R - 4) {
        EYE_OUTLINE
    } else if glint.x * glint.x + glint.y * glint.y <= 8 * 8 {
        EYE_WHITE
    } else if r2 > PUPIL_R * PUPIL_R {
        CLUB_RED
    } else {
        Rgb565::BLACK
    }
}

/// The square of screen that the iris covers when looking `gaze` away.
fn iris_area(gaze: Point) -> Rectangle {
    Rectangle::with_center(EYE_CENTRE + gaze, Size::new_equal(2 * IRIS_R as u32 + 3))
}

fn draw_eye_area(display: &mut impl DrawTarget<Color = Rgb565>, area: Rectangle, gaze: Point) {
    let area = area.intersection(&SCREEN);
    let _ = display.fill_contiguous(&area, area.points().map(|pixel| eye_pixel(pixel, gaze)));
}

/// Open eye from scratch.
fn draw_open_eye(display: &mut impl DrawTarget<Color = Rgb565>, gaze: Point) {
    draw_eye_area(display, SCREEN, gaze);
}

/// Moves the iris by repainting, in one pass, the area the old and the new
/// iris cover together - so nothing flickers.
fn move_iris(display: &mut impl DrawTarget<Color = Rgb565>, from: Point, to: Point) {
    let (old, new) = (iris_area(from), iris_area(to));
    let top_left = old.top_left.component_min(new.top_left);
    let bottom_right = (old.top_left + old.size).component_max(new.top_left + new.size);
    draw_eye_area(display, Rectangle::with_corners(top_left, bottom_right), to);
}

/// Fills one eye with big digits (one or two) in the middle, over a faded
/// club logo if there is one, on white.
fn draw_digits(
    display: &mut impl DrawTarget<Color = Rgb565>,
    logo: Option<&[u8]>,
    digits: &[usize],
    digit_colour: Rgb565,
) {
    // Where each digit goes: (glyph, area on screen).
    let total: u32 = digits.iter().map(|&d| GLYPHS[d].0).sum();
    let mut x = 120 - total as i32 / 2;
    let mut placed = [(0usize, Rectangle::zero()); 2];
    for (slot, &d) in placed.iter_mut().zip(digits) {
        let width = GLYPHS[d].0;
        let top_left = Point::new(x, 120 - GLYPH_HEIGHT as i32 / 2);
        *slot = (d, Rectangle::new(top_left, Size::new(width, GLYPH_HEIGHT)));
        x += width as i32;
    }
    let placed = &placed[..digits.len().min(2)];

    let logo_area = Rectangle::with_center(EYE_CENTRE, Size::new_equal(LOGO_SIZE));
    let colours = SCREEN.points().map(|pixel| {
        for (glyph, area) in placed {
            if area.contains(pixel) {
                let (width, fill, edge) = GLYPHS[*glyph];
                let at = pixel - area.top_left;
                let byte = at.y as usize * width.div_ceil(8) as usize + at.x as usize / 8;
                let bit = 0x80 >> (at.x % 8);
                if fill[byte] & bit != 0 {
                    return digit_colour;
                }
                if edge[byte] & bit != 0 {
                    return EYE_WHITE;
                }
            }
        }
        match logo {
            Some(logo) if logo_area.contains(pixel) => {
                let at = pixel - logo_area.top_left;
                let i = (at.y as usize * LOGO_SIZE as usize + at.x as usize) * 2;
                let colour = Rgb565::from(RawU16::new(u16::from_be_bytes([logo[i], logo[i + 1]])));
                // Fade the logo halfway to white so the digits stand out.
                Rgb565::new(
                    (colour.r() + 31) / 2,
                    (colour.g() + 63) / 2,
                    (colour.b() + 31) / 2,
                )
            }
            _ => EYE_WHITE,
        }
    });
    let _ = display.fill_contiguous(&SCREEN, colours);
}

/// The digits of a number up to 99: two of them, or one for a small number
/// unless `two` asks for a leading zero.
fn digits_of(number: u32, two: bool) -> ([usize; 2], usize) {
    let number = number.min(99);
    let digits = [(number / 10) as usize, (number % 10) as usize];
    if number >= 10 || two {
        (digits, 2)
    } else {
        ([digits[1], 0], 1)
    }
}

/// One team's half of the scoreboard: its goals over its logo.
fn draw_team(
    display: &mut impl DrawTarget<Color = Rgb565>,
    logo: &[u8],
    goals: u32,
    digit_colour: Rgb565,
) {
    let (digits, count) = digits_of(goals, false);
    draw_digits(display, Some(logo), &digits[..count], digit_colour);
}

/// A line of small text across the eye, centred, with its baseline at `y`.
fn draw_caption(display: &mut impl DrawTarget<Color = Rgb565>, text: &str, y: i32, colour: Rgb565) {
    let _ = Text::with_alignment(
        text,
        Point::new(120, y),
        MonoTextStyle::new(&FONT_10X20, colour),
        Alignment::Center,
    )
    .draw(display);
}

/// Where the captions go: above and below the big digits. The eye is round,
/// so the lines up there hold about 15 letters.
const CAPTION_TOP: i32 = 44;
const CAPTION_BOTTOM: i32 = 214;
const CAPTION_LETTERS: usize = 15;
const CAPTION_COLOUR: Rgb565 = Rgb565::new(9, 18, 9); // dark grey

const WEEKDAYS: [&str; 7] = [
    "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag",
];

/// What the sky is doing, as far as the robot can draw it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sky {
    Clear,
    Partly,
    Cloudy,
    Fog,
    Rain,
    Snow,
    Thunder,
}

impl Sky {
    /// From a WMO weather code, as weather services give it.
    fn from_code(code: u8) -> Self {
        match code {
            0 => Sky::Clear,
            1 | 2 => Sky::Partly,
            45 | 48 => Sky::Fog,
            51..=67 | 80..=82 => Sky::Rain,
            71..=77 | 85 | 86 => Sky::Snow,
            95..=99 => Sky::Thunder,
            _ => Sky::Cloudy,
        }
    }

    fn name(self, day: bool) -> &'static str {
        match self {
            Sky::Clear if day => "Sonnig",
            Sky::Clear => "Klar",
            Sky::Partly => "Heiter",
            Sky::Cloudy => "Bew\u{f6}lkt",
            Sky::Fog => "Nebel",
            Sky::Rain => "Regen",
            Sky::Snow => "Schnee",
            Sky::Thunder => "Gewitter",
        }
    }
}

const SUN_YELLOW: Rgb565 = Rgb565::new(31, 50, 0);
const CLOUD_GREY: Rgb565 = Rgb565::new(21, 43, 22);
const STORM_GREY: Rgb565 = Rgb565::new(11, 23, 13);
const RAIN_BLUE: Rgb565 = Rgb565::new(3, 26, 31);
const MOON_BLUE: Rgb565 = Rgb565::new(11, 28, 26);

/// A sun (or by night a moon) centred on `at`, `size` pixels across.
fn draw_sun(display: &mut impl DrawTarget<Color = Rgb565>, at: Point, size: u32, day: bool) {
    if !day {
        let _ = Circle::with_center(at, size)
            .into_styled(PrimitiveStyle::with_fill(MOON_BLUE))
            .draw(display);
        // Bite a piece out of it to leave a crescent.
        let bite = Point::new(size as i32 / 4, -(size as i32) / 6);
        let _ = Circle::with_center(at + bite, size * 4 / 5)
            .into_styled(PrimitiveStyle::with_fill(EYE_WHITE))
            .draw(display);
        return;
    }
    let (inner, outer) = (size as i32 * 5 / 8, size as i32);
    // Eight rays: the directions as (x, y) in sixteenths.
    for (dx, dy) in [(16, 0), (11, 11), (0, 16), (-11, 11), (-16, 0), (-11, -11), (0, -16), (11, -11)] {
        let _ = Line::new(
            at + Point::new(dx * inner / 16, dy * inner / 16),
            at + Point::new(dx * outer / 16, dy * outer / 16),
        )
        .into_styled(PrimitiveStyle::with_stroke(SUN_YELLOW, 6))
        .draw(display);
    }
    let _ = Circle::with_center(at, size)
        .into_styled(PrimitiveStyle::with_fill(SUN_YELLOW))
        .draw(display);
}

/// A cloud about 130 pixels wide, its flat underside centred on `at`.
fn draw_cloud(display: &mut impl DrawTarget<Color = Rgb565>, at: Point, colour: Rgb565) {
    let fill = PrimitiveStyle::with_fill(colour);
    for (dx, dy, size) in [(-38, -22, 46), (-6, -40, 70), (34, -24, 50)] {
        let _ = Circle::with_center(at + Point::new(dx, dy), size)
            .into_styled(fill)
            .draw(display);
    }
    let _ = Rectangle::new(at + Point::new(-40, -30), Size::new(76, 30))
        .into_styled(fill)
        .draw(display);
}

/// The weather as a picture, with its name underneath.
fn draw_sky(display: &mut impl DrawTarget<Color = Rgb565>, sky: Sky, day: bool) {
    let _ = display.clear(EYE_WHITE);
    let middle = Point::new(120, 112);
    match sky {
        Sky::Clear => draw_sun(display, middle, 76, day),
        Sky::Partly => {
            draw_sun(display, middle + Point::new(-28, -30), 56, day);
            draw_cloud(display, middle + Point::new(14, 44), CLOUD_GREY);
        }
        Sky::Cloudy => draw_cloud(display, middle + Point::new(0, 30), CLOUD_GREY),
        Sky::Fog => {
            for (row, half) in [(0, 60), (1, 76), (2, 52), (3, 70)] {
                let y = middle.y - 36 + row * 24;
                let _ = Line::new(Point::new(120 - half, y), Point::new(120 + half, y))
                    .into_styled(PrimitiveStyle::with_stroke(CLOUD_GREY, 8))
                    .draw(display);
            }
        }
        Sky::Rain => {
            draw_cloud(display, middle + Point::new(0, 8), CLOUD_GREY);
            for dx in [-36, -6, 24] {
                let top = middle + Point::new(dx + 10, 22);
                let _ = Line::new(top, top + Point::new(-12, 30))
                    .into_styled(PrimitiveStyle::with_stroke(RAIN_BLUE, 6))
                    .draw(display);
            }
        }
        Sky::Snow => {
            draw_cloud(display, middle + Point::new(0, 8), CLOUD_GREY);
            for (dx, dy) in [(-36, 30), (-4, 44), (28, 30), (-20, 58), (12, 62)] {
                let _ = Circle::with_center(middle + Point::new(dx, dy), 11)
                    .into_styled(PrimitiveStyle::with_fill(RAIN_BLUE))
                    .draw(display);
            }
        }
        Sky::Thunder => {
            draw_cloud(display, middle + Point::new(0, 8), STORM_GREY);
            let fill = PrimitiveStyle::with_fill(SUN_YELLOW);
            let top = middle + Point::new(6, 12);
            let _ = Triangle::new(top, top + Point::new(-26, 34), top + Point::new(2, 30))
                .into_styled(fill)
                .draw(display);
            let _ = Triangle::new(top + Point::new(-10, 24), top + Point::new(16, 22), top + Point::new(-16, 62))
                .into_styled(fill)
                .draw(display);
        }
    }
    draw_caption(display, sky.name(day), CAPTION_BOTTOM, CAPTION_COLOUR);
}

/// A temperature in big digits, with a minus sign if it is below zero.
fn draw_temperature(display: &mut impl DrawTarget<Color = Rgb565>, degrees: i8) {
    let (digits, count) = digits_of(degrees.unsigned_abs() as u32, false);
    draw_digits(display, None, &digits[..count], CLUB_RED);
    if degrees < 0 {
        let left = 120 - count as i32 * 46;
        let _ = Rectangle::new(Point::new(left - 24, 114), Size::new(20, 12))
            .into_styled(PrimitiveStyle::with_fill(CLUB_RED))
            .draw(display);
    }
}

/// The logo for a club, or the placeholder if there is none by that name.
fn logo_for(club: &str) -> &'static [u8] {
    LOGOS
        .iter()
        .find(|(name, _)| *name == club)
        .map_or(PLACEHOLDER, |(_, logo)| logo)
}

/// The logo for a club by its place in the list, or the placeholder.
fn logo_at(club: u8) -> &'static [u8] {
    LOGOS
        .get(club as usize)
        .map_or(PLACEHOLDER, |(_, logo)| logo)
}

/// Largest QR code we draw: 49 x 49 squares, which holds about 190 letters.
const QR_MAX: Version = Version::new(8);
/// The code is kept this small so that its corners stay inside the round
/// screen with a white margin around them.
const QR_PIXELS: i32 = 150;

/// Fills the screen with a QR code for `text` (white if it doesn't fit).
fn draw_qr(display: &mut impl DrawTarget<Color = Rgb565>, text: &str) {
    let mut scratch = [0u8; QR_MAX.buffer_len()];
    let mut squares = [0u8; QR_MAX.buffer_len()];
    let code = QrCode::encode_text(
        text,
        &mut scratch,
        &mut squares,
        QrCodeEcc::Low,
        Version::MIN,
        QR_MAX,
        None,
        true,
    );
    let Ok(code) = code else {
        let _ = display.clear(EYE_WHITE);
        return;
    };
    let scale = QR_PIXELS / code.size();
    let corner = 120 - code.size() * scale / 2;
    let colours = SCREEN.points().map(|pixel| {
        let x = (pixel.x - corner).div_euclid(scale);
        let y = (pixel.y - corner).div_euclid(scale);
        // Outside the code get_module answers "light".
        if code.get_module(x, y) {
            Rgb565::BLACK
        } else {
            EYE_WHITE
        }
    });
    let _ = display.fill_contiguous(&SCREEN, colours);
}

/// A few centred lines of text on a white screen.
fn draw_lines(display: &mut impl DrawTarget<Color = Rgb565>, lines: &[(&str, Rgb565)]) {
    let _ = display.clear(EYE_WHITE);
    let top = 120 - (lines.len() as i32 - 1) * 13 + 6;
    for (i, (line, colour)) in lines.iter().enumerate() {
        let _ = Text::with_alignment(
            line,
            Point::new(120, top + i as i32 * 26),
            MonoTextStyle::new(&FONT_10X20, *colour),
            Alignment::Center,
        )
        .draw(display);
    }
}

/// What the two eye screens currently show, so they are only redrawn when
/// it changes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    Nothing,
    /// Looking around, blinking.
    Eyes,
    /// Squeezed shut with joy.
    Happy,
    /// Squeezed shut with joy, with confetti falling: the birthday song.
    Birthday,
    /// Bayern's goals and the opponent (place in the list of logos).
    Score(u8, u8),
    /// How to join the robot's hotspot.
    Setup,
    /// QR code for the control page; the number tells different links apart.
    Link(u32),
    /// The time: hours in one eye, minutes in the other.
    Clock {
        hour: u8,
        minute: u8,
        weekday: u8,
        day: u8,
        month: u8,
    },
    /// The weather: a picture in one eye, the temperature in the other. The
    /// last number tells different places apart.
    Weather {
        sky: Sky,
        day: bool,
        temperature: i8,
        high: i8,
        low: i8,
        place: u32,
    },
}

/// How long each page stays in the eyes when several take turns.
const PAGE_MS: u64 = 12_000;

/// The pages that take turns in the eyes right now, and which of them is up.
fn page_now(settings: &Settings, now: Instant) -> Scene {
    let clock = net::clock().map(|clock| {
        let since = (now - clock.told_at).as_secs() as u32;
        let seconds = (clock.seconds + since) % 86_400;
        Scene::Clock {
            hour: (seconds / 3600) as u8,
            minute: (seconds / 60 % 60) as u8,
            weekday: clock.weekday,
            day: clock.day,
            month: clock.month,
        }
    });
    let weather = net::weather().map(|weather| Scene::Weather {
        sky: Sky::from_code(weather.code),
        day: weather.day,
        temperature: weather.temperature,
        high: weather.high,
        low: weather.low,
        place: weather
            .place
            .bytes()
            .fold(0, |sum, b| sum.wrapping_mul(31) + b as u32),
    });
    // (page, what it shows, for how long); a page with nothing to show yet
    // (no time or weather from the website so far) is left out.
    let pages = [
        (store::PAGE_EYES, Some(Scene::Eyes), LOOK_AROUND_MS),
        (
            store::PAGE_SCORE,
            Some(Scene::Score(settings.goals, settings.opponent)),
            PAGE_MS,
        ),
        (store::PAGE_CLOCK, clock, PAGE_MS),
        (store::PAGE_WEATHER, weather, PAGE_MS),
    ];
    let showing = || {
        pages
            .iter()
            .filter(|(page, scene, _)| settings.pages & page != 0 && scene.is_some())
            .map(|(_, scene, ms)| (scene.unwrap_or(Scene::Eyes), *ms))
    };
    let total: u64 = showing().map(|(_, ms)| ms).sum();
    if total == 0 {
        return Scene::Eyes;
    }
    let mut into_cycle = now.as_millis() % total;
    for (scene, ms) in showing() {
        if into_cycle < ms {
            return scene;
        }
        into_cycle -= ms;
    }
    Scene::Eyes
}

/// The colour of one pixel of the happy, squeezed-shut eye: a white arch on
/// the eyelid.
fn happy_pixel(pixel: Point) -> Rgb565 {
    let from_centre = pixel - Point::new(120, 150);
    let distance_squared = from_centre.x * from_centre.x + from_centre.y * from_centre.y;
    if from_centre.y < 0 && (64 * 64..86 * 86).contains(&distance_squared) {
        EYE_WHITE
    } else {
        EYE_LID
    }
}

/// A piece of confetti falling past the happy eye. Positions and speeds are
/// in sixteenths of a pixel.
#[derive(Clone, Copy)]
struct Confetti {
    x: i32,
    y: i32,
    sideways: i32,
    down: i32,
    colour: Rgb565,
}

const CONFETTI_PIECES: usize = 16;
const CONFETTI_SIZE: u32 = 9;
const CONFETTI_COLOURS: [Rgb565; 6] = [
    Rgb565::new(31, 56, 0),  // yellow
    Rgb565::new(31, 63, 31), // white
    Rgb565::new(4, 40, 31),  // light blue
    Rgb565::new(6, 56, 8),   // green
    Rgb565::new(31, 28, 26), // pink
    Rgb565::new(31, 38, 0),  // orange
];

impl Confetti {
    /// A new piece above the screen (or, to begin with, anywhere on it).
    fn new(rng: &mut u32, anywhere: bool) -> Self {
        let r = next_random(rng);
        Self {
            x: (r % 232) as i32 * 16,
            y: if anywhere { ((r >> 8) % 240) as i32 * 16 } else { -16 * CONFETTI_SIZE as i32 },
            sideways: ((r >> 16) % 33) as i32 - 16,
            down: 28 + ((r >> 21) % 40) as i32,
            colour: CONFETTI_COLOURS[(r >> 27) as usize % CONFETTI_COLOURS.len()],
        }
    }

    fn area(&self) -> Rectangle {
        Rectangle::new(Point::new(self.x / 16, self.y / 16), Size::new_equal(CONFETTI_SIZE))
            .intersection(&SCREEN)
    }

    /// Moves the piece one frame on: rubs it out where it was (putting the
    /// happy eye back) and draws it where it is now.
    fn fall(&mut self, display: &mut impl DrawTarget<Color = Rgb565>, rng: &mut u32) {
        let was = self.area();
        self.x += self.sideways;
        self.y += self.down;
        if self.y > 240 * 16 {
            *self = Self::new(rng, false);
        }
        let now = self.area();
        if was != now {
            let _ = display.fill_contiguous(&was, was.points().map(happy_pixel));
        }
        let _ = display.fill_solid(&now, self.colour);
    }
}

/// Happy, squeezed-shut eye: a white arch on the eyelid.
fn draw_happy_eye(display: &mut impl DrawTarget<Color = Rgb565>) {
    let _ = display.clear(EYE_LID);
    let _ = Circle::with_center(Point::new(120, 150), 150)
        .into_styled(PrimitiveStyle::with_stroke(EYE_WHITE, 22))
        .draw(display);
    // Cover the lower half of the circle, leaving the arch.
    let _ = Rectangle::new(Point::new(0, 150), Size::new(240, 90))
        .into_styled(PrimitiveStyle::with_fill(EYE_LID))
        .draw(display);
}

/// Sends one command to the DFPlayer Mini MP3 module (9600 baud serial).
/// Frame: 7E FF 06 <command> 00 <parameter high> <parameter low> <checksum> EF
fn dfplayer_command(uart: &mut Uart<'_, esp_hal::Blocking>, command: u8, parameter: u16) {
    let [high, low] = parameter.to_be_bytes();
    let body = [0xFF, 0x06, command, 0x00, high, low];
    let sum: u16 = body.iter().map(|&b| b as u16).sum();
    let [check_high, check_low] = 0u16.wrapping_sub(sum).to_be_bytes();
    let frame = [
        0x7E, body[0], body[1], body[2], body[3], body[4], body[5], check_high, check_low, 0xEF,
    ];
    let mut sent = 0;
    while sent < frame.len() {
        sent += uart.write(&frame[sent..]).unwrap();
    }
    uart.flush().unwrap();
}

/// Collects whatever the DFPlayer sends back within `ms` and logs it as hex.
/// Everything else waits meanwhile, so keep `ms` short.
fn dfplayer_listen(uart: &mut Uart<'_, esp_hal::Blocking>, ms: u64, what: &str) {
    let mut bytes = [0u8; 48];
    let mut count = 0;
    let mut errors = 0;
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(ms) {
        if uart.read_ready() {
            let mut one = [0u8; 1];
            match uart.read_buffered(&mut one) {
                Ok(1) if count < bytes.len() => {
                    bytes[count] = one[0];
                    count += 1;
                }
                Ok(_) => {}
                Err(_) => errors += 1,
            }
        }
    }
    info!(
        "{}: {} bytes {:02X?}, {} errors",
        what,
        count,
        &bytes[..count],
        errors
    );
}

const DFPLAYER_SELECT_SOURCE: u8 = 0x09;
const DFPLAYER_SOURCE_SD_CARD: u16 = 2;
const DFPLAYER_SET_VOLUME: u8 = 0x06; // parameter 0..=30
const DFPLAYER_STOP: u8 = 0x16;
const DFPLAYER_PLAY_TRACK: u8 = 0x03; // parameter: track number, 1 = first file on the card

/// xorshift pseudo-random number generator.
fn next_random(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    esp_println::logger::init_logger_from_env();

    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    // Memory for the Wi-Fi driver and for text built at run time.
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: 64 * 1024);
    esp_alloc::heap_allocator!(size: 40 * 1024);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    // Wi-Fi, the setup hotspot and the connection to the website all run
    // alongside the loop below.
    let home_network = net::start(spawner, peripherals.WIFI, peripherals.FLASH);

    // Onboard LED: GPIO8 on most ESP32-C3 boards (often active-low).
    let mut led = Output::new(peripherals.GPIO8, Level::High, OutputConfig::default());

    // Servo signal wires: one arm on GPIO4, the other on GPIO2, driven by the
    // LEDC PWM peripheral at 50 Hz.
    let mut ledc = Ledc::new(peripherals.LEDC);
    ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);

    let mut servo_timer = ledc.timer::<LowSpeed>(timer::Number::Timer0);
    servo_timer
        .configure(timer::config::Config {
            duty: timer::config::Duty::Duty14Bit,
            clock_source: timer::LSClockSource::APBClk,
            frequency: Rate::from_hz(50),
        })
        .unwrap();

    let mut servo = ledc.channel(channel::Number::Channel0, peripherals.GPIO4);
    servo
        .configure(channel::config::Config {
            timer: &servo_timer,
            duty_pct: 0,
            drive_mode: DriveMode::PushPull,
        })
        .unwrap();
    let mut other_servo = ledc.channel(channel::Number::Channel1, peripherals.GPIO2);
    other_servo
        .configure(channel::config::Config {
            timer: &servo_timer,
            duty_pct: 0,
            drive_mode: DriveMode::PushPull,
        })
        .unwrap();

    // LED strip data wire on GPIO5, driven by the RMT peripheral.
    let rmt_freq = Rate::from_mhz(80);
    let rmt = Rmt::new(peripherals.RMT, rmt_freq).unwrap();
    let mut strip =
        RmtSmartLeds::<{ buffer_size::<RGB8>(NUM_LEDS) }, _, RGB8, color_order::Grb>::new_with_memsize(
            WS2812_TIMING,
            rmt.channel0,
            peripherals.GPIO5,
            2,
            rmt_freq,
        )
        .unwrap();

    // LED animation, advanced one step per frame. With `Some(ms into the
    // tune)` it plays the light show for the celebration tune; with `None`
    // it shows the idle robot eye. `on` is the "lights" setting.
    let mut pixels = [RGB8::default(); NUM_LEDS];
    let mut frame: u32 = 0;
    let mut rng: u32 = 0x1234_5678;
    // Robot eye state. Positions are in 1/256ths of an LED and not wrapped,
    // so the pupil can spin several laps round the ring.
    const RING: i32 = NUM_LEDS as i32 * 256;
    let mut pupil: i32 = 0;
    let mut pupil_target: i32 = 0;
    let mut glance_in: u32 = 0; // frames until the eye darts somewhere new
    let mut blink_in: u32 = 100; // frames until the next double blink
    let mut dark = false;
    let mut animate_leds = move |tune_ms: Option<u32>, rainbow: bool, how: Settings| {
        if !how.lights {
            // Send "all off" once so the ring goes dark, then leave it.
            if !dark {
                dark = true;
                let _ = strip.write([RGB8::default(); NUM_LEDS]);
            }
            return;
        }
        dark = false;
        frame = frame.wrapping_add(1);
        // The chosen brightness is for the everyday glow; celebrations are
        // always at full strength.
        let mut level = if tune_ms.is_some() || rainbow {
            LED_BRIGHTNESS
        } else {
            (LED_BRIGHTNESS as u32 * how.brightness as u32 / 100).max(2) as u8
        };
        let [red, green, blue] = how.colour;
        let colour = RGB8::new(red, green, blue);
        let dimmed = |part: u32| {
            RGB8::new(
                (red as u32 * part / 255) as u8,
                (green as u32 * part / 255) as u8,
                (blue as u32 * part / 255) as u8,
            )
        };

        match tune_ms {
            // Birthday: a rainbow turning round the ring, once every 2 seconds.
            None if rainbow => {
                for (i, pixel) in pixels.iter_mut().enumerate() {
                    let hue = (i * 256 / NUM_LEDS) as u32 + frame * 256 / 100;
                    *pixel = hsv2rgb(Hsv {
                        hue: hue as u8,
                        sat: 255,
                        val: 255,
                    });
                }
            }
            // A slow rainbow: once round in six seconds.
            None if how.ring == Ring::Rainbow => {
                for (i, pixel) in pixels.iter_mut().enumerate() {
                    let hue = (i * 256 / NUM_LEDS) as u32 + frame * 256 / 300;
                    *pixel = hsv2rgb(Hsv {
                        hue: hue as u8,
                        sat: 255,
                        val: 255,
                    });
                }
            }
            // The whole ring breathing: four seconds in and out, never quite dark.
            None if how.ring == Ring::Pulse => {
                let step = frame % 200;
                let ramp = if step < 100 { step } else { 200 - step }; // 0..=100
                pixels.fill(dimmed(30 + ramp * ramp * 225 / 10_000));
            }
            None if how.ring == Ring::Steady => pixels.fill(colour),
            // A point of light running round, once in 1.6 seconds, with a tail.
            None if how.ring == Ring::Chase => {
                let head = (frame as i32 * RING / 80).rem_euclid(RING);
                for (i, pixel) in pixels.iter_mut().enumerate() {
                    let behind = (head - i as i32 * 256).rem_euclid(RING) as u32;
                    let tail = 6 * 256;
                    *pixel = if behind < tail {
                        let part = (tail - behind) * 255 / tail;
                        dimmed(part * part / 255)
                    } else {
                        dimmed(6)
                    };
                }
            }
            // Sparkles coming and going.
            None if how.ring == Ring::Sparkle => {
                for pixel in pixels.iter_mut() {
                    if next_random(&mut rng) % 40 == 0 {
                        *pixel = colour;
                    } else {
                        pixel.r = (pixel.r as u16 * 15 / 16) as u8;
                        pixel.g = (pixel.g as u16 * 15 / 16) as u8;
                        pixel.b = (pixel.b as u16 * 15 / 16) as u8;
                    }
                }
            }
            // Excited robot eye: a red iris with a fast pulse and a white pupil
            // that darts around, trembles, whirls round the ring and double-blinks.
            None => {
                // Dart to a new spot every 0.2-0.7 s; one time in four, whirl
                // two full laps on the way there.
                if glance_in == 0 {
                    let r = next_random(&mut rng);
                    let hop = (r % 3) as i32 + 1; // 1..=3 LEDs
                    let direction = if (r >> 4) & 1 == 0 { 1 } else { -1 };
                    let laps = if (r >> 8) % 4 == 0 { 2 * RING } else { 0 };
                    pupil_target = pupil + direction * (hop * 256 + laps);
                    glance_in = 10 + (r >> 12) % 25;
                } else {
                    glance_in -= 1;
                }
                // Snap towards the target: cover a quarter of the gap each frame.
                let gap = pupil_target - pupil;
                pupil += if gap.abs() < 8 { gap } else { gap / 4 };

                // Tremble: up to a fifth of an LED either way.
                let tremble = (next_random(&mut rng) % 100) as i32 - 50;
                let centre = (pupil + tremble).rem_euclid(RING);

                // Iris: red, pulsing quickly (0.4 s per beat).
                let beat = frame % 20;
                let ramp = if beat < 10 { beat } else { 20 - beat }; // 0..=10
                let red = (130 + ramp * 12) as u8;

                // Double blink: dark, open, dark - 60 ms each.
                let blinking = matches!(blink_in, 0..=2 | 6..=8);
                blink_in = if blink_in == 0 {
                    100 + next_random(&mut rng) % 150 // every 2-5 s
                } else {
                    blink_in - 1
                };

                for (i, pixel) in pixels.iter_mut().enumerate() {
                    // Distance round the ring from this LED to the pupil centre.
                    let d = (i as i32 * 256 - centre).rem_euclid(RING);
                    let d = d.min(RING - d);
                    // Pupil: white at the centre, fading out over 1.5 LEDs.
                    let white = if d < 384 {
                        (255 - d * 255 / 384) as u8
                    } else {
                        0
                    };
                    *pixel = if blinking {
                        RGB8::default()
                    } else {
                        RGB8::new(red.max(white), white, white)
                    };
                }
            }
            // Light show for the celebration tune: three patterns in red
            // and white, taking turns every 16 beats, flashing on the beat.
            Some(t) => {
                let (beat, into_beat) = beat_at(t);
                let flash = fade_out(into_beat, 250);
                match (beat / 16) % 3 {
                    // Red and white whirl round the ring.
                    0 => {
                        let step = (t / 60) as usize;
                        for (i, pixel) in pixels.iter_mut().enumerate() {
                            *pixel = if (i + step) % 4 < 2 {
                                red_white(0, 255)
                            } else {
                                red_white(255, flash)
                            };
                        }
                    }
                    // Red and white swap places on every beat.
                    1 => {
                        let glow = flash.max(120);
                        for (i, pixel) in pixels.iter_mut().enumerate() {
                            *pixel = if (i % 2 == 0) == (beat % 2 == 0) {
                                red_white(0, glow)
                            } else {
                                red_white(glow, 0)
                            };
                        }
                    }
                    // Red and white sparkles.
                    _ => {
                        for pixel in pixels.iter_mut() {
                            let r = next_random(&mut rng);
                            if r % 12 == 0 {
                                *pixel = if (r >> 8) & 1 == 0 {
                                    red_white(255, 0)
                                } else {
                                    red_white(0, 255)
                                };
                            } else {
                                pixel.r = (pixel.r as u16 * 7 / 8) as u8;
                                pixel.g = (pixel.g as u16 * 7 / 8) as u8;
                                pixel.b = (pixel.b as u16 * 7 / 8) as u8;
                            }
                        }
                    }
                }
                // Dim out over the last second and a half.
                let left = TUNE_MS.saturating_sub(t);
                level = (LED_BRIGHTNESS as u32 * left.min(1500) / 1500) as u8;
            }
        }

        let _ = strip.write(brightness(gamma(pixels.iter().cloned()), level));
    };

    // Two round 240x240 displays (GC9A01) as eyes, sharing one SPI bus:
    // SCL -> GPIO0, SDA -> GPIO1, DC -> GPIO3, RST -> GPIO20 on both;
    // CS of the left eye -> GPIO21, CS of the right eye -> GPIO10.
    let spi = Spi::new(
        peripherals.SPI2,
        SpiConfig::default()
            .with_frequency(Rate::from_mhz(8))
            .with_mode(Mode::_0),
    )
    .unwrap()
    .with_sck(peripherals.GPIO0)
    .with_mosi(peripherals.GPIO1);
    let eyes_selected = Cell::new(BOTH_EYES);
    let eye_select = EyeSelect {
        left: Output::new(peripherals.GPIO21, Level::High, OutputConfig::default()),
        right: Output::new(peripherals.GPIO10, Level::High, OutputConfig::default()),
        which: &eyes_selected,
    };
    let display_dc = Output::new(peripherals.GPIO3, Level::Low, OutputConfig::default());
    let display_rst = Output::new(peripherals.GPIO20, Level::High, OutputConfig::default());
    let mut display_buffer = [0u8; 512];
    let display_interface = SpiInterface::new(
        ExclusiveDevice::new_no_delay(spi, eye_select).unwrap(),
        display_dc,
        &mut display_buffer,
    );
    let mut display = Builder::new(GC9A01, display_interface)
        .reset_pin(display_rst)
        .invert_colors(ColorInversion::Inverted)
        .color_order(ColorOrder::Bgr)
        .init(&mut Delay::new())
        .unwrap();

    // Eye state: where the eyes look, and timers for glances and blinks.
    let mut gaze = Point::zero();
    let mut glance_in: u32 = 50; // frames until the eyes look somewhere new
    let mut blink_in: u32 = 150; // frames until the next blink or wink
    let mut eyes_shut_for: u32 = 0; // frames left with the lids closed
    let mut eye_rng: u32 = 0x0BAD_5EED;
    let mut scene = Scene::Nothing;
    let mut confetti = [Confetti::new(&mut eye_rng, true); CONFETTI_PIECES];

    // DFPlayer Mini MP3 module: ESP GPIO6 (TX) -> module RX, GPIO7 (RX) <- module TX.
    let mut dfplayer = Uart::new(peripherals.UART1, UartConfig::default().with_baudrate(9600))
        .unwrap()
        .with_tx(peripherals.GPIO6)
        .with_rx(peripherals.GPIO7);
    // The MP3 module needs a moment after power-up to read its SD card.
    let player_ready_at = Instant::now() + Duration::from_millis(2500);
    let mut player_ready = false;

    let mut arms = (DOWN, DOWN);
    servo.set_duty_hw(angle_to_duty(servo_angles(arms.0).0));
    other_servo.set_duty_hw(angle_to_duty(servo_angles(arms.1).1));

    let mut settings = net::settings();
    let mut party_started: Option<Instant> = None;
    let mut show_link_until: Option<Instant> = None;
    let mut online = false;
    let mut link_shown = false;
    let mut birthday_started: Option<Instant> = None;
    let mut frame_count: u32 = 0;

    loop {
        let frame_start = Instant::now();
        frame_count = frame_count.wrapping_add(1);

        // The MP3 module, once it has woken up: play from the SD card (this
        // module starts on "USB stick") at the chosen volume.
        if !player_ready && frame_start >= player_ready_at {
            dfplayer_command(
                &mut dfplayer,
                DFPLAYER_SELECT_SOURCE,
                DFPLAYER_SOURCE_SD_CARD,
            );
            dfplayer_listen(&mut dfplayer, 100, "select SD card");
            dfplayer_command(&mut dfplayer, DFPLAYER_SET_VOLUME, settings.volume as u16);
            dfplayer_listen(&mut dfplayer, 50, "set volume");
            dfplayer_command(&mut dfplayer, DFPLAYER_STOP, 0);
            player_ready = true;
        }

        // Settings changed on the web page.
        let new_settings: Settings = net::settings();
        if new_settings != settings {
            if player_ready && new_settings.volume != settings.volume {
                dfplayer_command(
                    &mut dfplayer,
                    DFPLAYER_SET_VOLUME,
                    new_settings.volume as u16,
                );
            }
            if player_ready && settings.sound && !new_settings.sound {
                dfplayer_command(&mut dfplayer, DFPLAYER_STOP, 0);
            }
            // Choosing what the eyes show takes effect at once, even while
            // the QR code is up.
            if new_settings.pages != settings.pages {
                show_link_until = None;
            }
            settings = new_settings;
        }

        // Requests from the web page.
        let mut birthday_wanted = false;
        while let Ok(event) = net::EVENTS.try_receive() {
            match event {
                Event::Celebrate if party_started.is_none() => {
                    info!("celebrating");
                    birthday_started = None;
                    if settings.sound && player_ready {
                        dfplayer_command(&mut dfplayer, DFPLAYER_PLAY_TRACK, 1);
                    }
                    party_started = Some(frame_start);
                }
                Event::Celebrate => {} // already at it
                Event::Play(track) if (2..=LAST_TRACK).contains(&track) => {
                    info!("playing song {track}");
                    party_started = None;
                    birthday_started = None;
                    if settings.sound && player_ready {
                        dfplayer_command(&mut dfplayer, DFPLAYER_PLAY_TRACK, track as u16);
                    }
                }
                Event::Play(_) => {}
                Event::Birthday => birthday_wanted = true,
                Event::Stop => {
                    party_started = None;
                    birthday_started = None;
                    if player_ready {
                        dfplayer_command(&mut dfplayer, DFPLAYER_STOP, 0);
                    }
                }
                Event::ShowQr => show_link_until = Some(frame_start + Duration::from_millis(QR_MS)),
            }
        }

        // Show the link once whenever the robot has just reached its website.
        if frame_count % 25 == 0 {
            let now_online = net::website_reached() && !net::link().is_empty();
            if now_online && !online && !link_shown {
                link_shown = true; // only the first time after switching on
                if net::fresh_wifi() {
                    info!("online with new Wi-Fi details");
                    net::greeted();
                    birthday_wanted = true;
                }
                info!(
                    "address on the home network: {:?}",
                    home_network.config_v4().map(|c| c.address)
                );
                show_link_until = Some(frame_start + Duration::from_millis(QR_MS));
            }
            online = now_online;
        }

        // Celebration: lights and arm in time with the tune.
        let party_ms = party_started.map(|started| (frame_start - started).as_millis() as u32);
        if party_ms.is_some_and(|ms| ms >= AUDIO_DELAY_MS + TUNE_MS) {
            party_started = None;
        }
        let tune_ms = party_ms
            .and_then(|ms| ms.checked_sub(AUDIO_DELAY_MS))
            .filter(|&t| t < TUNE_MS);
        led.set_level(if tune_ms.is_some() {
            Level::Low
        } else {
            Level::High
        });
        // The birthday song, with rainbow, dance and confetti. The QR code
        // waits until it is over.
        if birthday_wanted {
            info!("birthday song");
            party_started = None;
            birthday_started = Some(frame_start);
            if settings.sound && player_ready {
                dfplayer_command(&mut dfplayer, DFPLAYER_PLAY_TRACK, BIRTHDAY_TRACK as u16);
            }
            if let Some(until) = show_link_until.as_mut() {
                *until += Duration::from_millis(BIRTHDAY_MS as u64);
            }
        }
        let birthday_ms = birthday_started
            .map(|started| (frame_start - started).as_millis() as u32)
            .filter(|&ms| ms < BIRTHDAY_MS);
        if birthday_ms.is_none() {
            birthday_started = None;
            // If the song was cut short, the QR code has its turn now.
            let latest = frame_start + Duration::from_millis(QR_MS);
            if show_link_until.is_some_and(|until| until > latest) {
                show_link_until = Some(latest);
            }
        }
        let targets = birthday_arm_targets(birthday_ms).unwrap_or(arm_targets(tune_ms));
        arms.0 += (targets.0 - arms.0).clamp(-ARM_SPEED, ARM_SPEED);
        arms.1 += (targets.1 - arms.1).clamp(-ARM_SPEED, ARM_SPEED);
        servo.set_duty_hw(angle_to_duty(servo_angles(arms.0).0));
        other_servo.set_duty_hw(angle_to_duty(servo_angles(arms.1).1));
        animate_leds(tune_ms, birthday_ms.is_some(), settings);

        // What the eyes should show right now.
        let showing_link = show_link_until.is_some_and(|until| frame_start < until);
        let link = if showing_link {
            net::link()
        } else {
            alloc::string::String::new()
        };
        let wanted = if tune_ms.is_some() {
            Scene::Happy
        } else if net::setup_mode() {
            Scene::Setup
        } else if birthday_ms.is_some() {
            Scene::Birthday
        } else if !link.is_empty() {
            // Any change of the link gives a different number.
            Scene::Link(
                link.bytes()
                    .fold(link.len() as u32, |sum, b| sum.wrapping_mul(31) + b as u32),
            )
        } else {
            page_now(&settings, frame_start)
        };

        if wanted != scene {
            scene = wanted;
            eyes_shut_for = 0;
            eyes_selected.set(BOTH_EYES);
            match scene {
                Scene::Nothing => {}
                Scene::Eyes => draw_open_eye(&mut display, gaze),
                Scene::Happy => draw_happy_eye(&mut display),
                Scene::Birthday => {
                    draw_happy_eye(&mut display);
                    for piece in confetti.iter_mut() {
                        *piece = Confetti::new(&mut eye_rng, true);
                    }
                }
                Scene::Score(goals, opponent) => {
                    // Left eye: Bayern. Right eye: the opponent.
                    eyes_selected.set(LEFT_EYE);
                    draw_team(&mut display, logo_for(BAYERN), goals as u32, CLUB_RED);
                    eyes_selected.set(RIGHT_EYE);
                    draw_team(
                        &mut display,
                        logo_at(opponent),
                        OPPONENT_GOALS_SHOWN,
                        Rgb565::new(6, 12, 7),
                    );
                }
                Scene::Setup => {
                    // Left eye: a QR code that makes a phone join the robot's
                    // hotspot. Right eye: the same details to type by hand.
                    eyes_selected.set(LEFT_EYE);
                    let join = format!(
                        "WIFI:T:WPA;S:{};P:{};;",
                        net::HOTSPOT_NAME,
                        net::HOTSPOT_PASSWORD
                    );
                    draw_qr(&mut display, &join);
                    eyes_selected.set(RIGHT_EYE);
                    draw_lines(
                        &mut display,
                        &[
                            ("WLAN:", EYE_OUTLINE),
                            (net::HOTSPOT_NAME, Rgb565::BLACK),
                            ("Passwort:", EYE_OUTLINE),
                            (net::HOTSPOT_PASSWORD, Rgb565::BLACK),
                        ],
                    );
                }
                Scene::Link(_) => draw_qr(&mut display, &link),
                Scene::Clock {
                    hour,
                    minute,
                    weekday,
                    day,
                    month,
                } => {
                    eyes_selected.set(LEFT_EYE);
                    let (digits, count) = digits_of(hour as u32, false);
                    draw_digits(&mut display, None, &digits[..count], CLUB_RED);
                    let weekday = WEEKDAYS.get(weekday as usize).copied().unwrap_or("");
                    draw_caption(&mut display, weekday, CAPTION_BOTTOM, CAPTION_COLOUR);
                    eyes_selected.set(RIGHT_EYE);
                    let (digits, count) = digits_of(minute as u32, true);
                    draw_digits(&mut display, None, &digits[..count], CLUB_RED);
                    let date = format!("{day}.{month}.");
                    draw_caption(&mut display, &date, CAPTION_BOTTOM, CAPTION_COLOUR);
                }
                Scene::Weather {
                    sky,
                    day,
                    temperature,
                    high,
                    low,
                    ..
                } => {
                    eyes_selected.set(LEFT_EYE);
                    draw_sky(&mut display, sky, day);
                    eyes_selected.set(RIGHT_EYE);
                    draw_temperature(&mut display, temperature);
                    let place = net::weather().map(|weather| weather.place).unwrap_or_default();
                    let place: alloc::string::String =
                        place.chars().take(CAPTION_LETTERS).collect();
                    draw_caption(&mut display, &place, CAPTION_TOP, CAPTION_COLOUR);
                    let range = format!("{low}\u{b0} bis {high}\u{b0}C");
                    draw_caption(&mut display, &range, CAPTION_BOTTOM, CAPTION_COLOUR);
                }
            }
            eyes_selected.set(BOTH_EYES);
        } else if scene == Scene::Eyes {
            // Look around, blink, and now and then wink.
            if eyes_shut_for > 0 {
                eyes_shut_for -= 1;
                if eyes_shut_for == 0 {
                    draw_open_eye(&mut display, gaze); // still only the shut eye(s)
                    eyes_selected.set(BOTH_EYES);
                }
            } else if blink_in == 0 {
                let r = next_random(&mut eye_rng);
                // One time in five, wink the right eye only.
                eyes_selected.set(if r % 5 == 0 { RIGHT_EYE } else { BOTH_EYES });
                let _ = display.clear(EYE_LID);
                eyes_shut_for = if r % 5 == 0 { 15 } else { 5 };
                blink_in = 120 + (r >> 8) % 200; // every 2.4-6.4 s
            } else if glance_in == 0 {
                let r = next_random(&mut eye_rng);
                let target = Point::new((r % 73) as i32 - 36, ((r >> 8) % 49) as i32 - 24);
                move_iris(&mut display, gaze, target);
                gaze = target;
                glance_in = 30 + (r >> 16) % 90; // every 0.6-2.4 s
            } else {
                blink_in -= 1;
                glance_in -= 1;
            }
        } else if scene == Scene::Birthday {
            for piece in confetti.iter_mut() {
                piece.fall(&mut display, &mut eye_rng);
            }
        }

        // Let the network tasks run, then wait out the rest of the frame.
        embassy_futures::yield_now().await;
        Timer::at(frame_start + Duration::from_millis(FRAME_MS)).await;
    }
}

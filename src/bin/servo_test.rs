//! For mounting the arms. Holds both servos at the "arms hanging down" end
//! of their travel for 30 seconds, then slowly raises them to the other end
//! ("arms straight up"), holds, lowers them again, and repeats.
//! Servo 1 is on GPIO4, servo 2 (mounted mirrored) on GPIO2. Flash with:
//!   cargo run --release --bin servo_test
#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::delay::Delay;
use esp_hal::gpio::DriveMode;
use esp_hal::ledc::channel::{self, ChannelHW, ChannelIFace};
use esp_hal::ledc::timer::{self, TimerIFace};
use esp_hal::ledc::{LSGlobalClkSource, Ledc, LowSpeed};
use esp_hal::time::Rate;
use log::info;

esp_bootloader_esp_idf::esp_app_desc!();

/// Pulse width in microseconds: 1500 is the middle, 10 per degree.
fn duty(pulse_us: u32) -> u32 {
    pulse_us * (1 << 14) / 20_000
}

#[esp_hal::main]
fn main() -> ! {
    esp_println::logger::init_logger_from_env();
    let peripherals = esp_hal::init(esp_hal::Config::default());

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
    let mut one = ledc.channel(channel::Number::Channel0, peripherals.GPIO4);
    let mut two = ledc.channel(channel::Number::Channel1, peripherals.GPIO2);
    for servo in [&mut one, &mut two] {
        servo
            .configure(channel::config::Config {
                timer: &servo_timer,
                duty_pct: 0,
                drive_mode: DriveMode::PushPull,
            })
            .unwrap();
    }

    let delay = Delay::new();
    // Pulse widths in microseconds; 10 degrees short of each end of the
    // servo's travel, so it never strains against its stop.
    const DOWN: i32 = 700;
    const UP: i32 = 2300;
    let set = |pulse: i32| {
        one.set_duty_hw(duty((3000 - pulse) as u32));
        two.set_duty_hw(duty(pulse as u32));
    };
    loop {
        info!("arms DOWN for 30 seconds: mount them pointing straight down");
        set(DOWN);
        delay.delay_millis(30_000);
        info!("raising");
        for pulse in (DOWN..=UP).step_by(8) {
            set(pulse);
            delay.delay_millis(20);
        }
        info!("arms UP");
        delay.delay_millis(4_000);
        for pulse in (DOWN..=UP).rev().step_by(8) {
            set(pulse);
            delay.delay_millis(20);
        }
    }
}

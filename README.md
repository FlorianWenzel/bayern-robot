# Bayern robot

A small desk robot for an FC Bayern fan, built as a birthday present. It
stands on the desk, looks around, and when Bayern score it throws its arms
up, plays the goal anthem and lights up in red and white.

It is an ESP32-C3 with two round displays for eyes, two servo arms, a ring of
LEDs in its base and an MP3 player, in a resin-printed body. A small website
controls it and tells it about the matches.

| Waiting for Wi-Fi | Scoreboard | Birthday |
|:---:|:---:|:---:|
| <img src="docs/images/setup.jpg" width="260" alt="The robot in setup mode: a QR code in one eye, the hotspot's name and password in the other"> | <img src="docs/images/scoreboard.gif" width="260" alt="The robot showing the score in its eyes, the ring in its base glowing red"> | <img src="docs/images/birthday.gif" width="260" alt="The robot dancing with squeezed-shut happy eyes, confetti and a rainbow round its base"> |

## What it does

- **Celebrates Bayern's goals.** The website follows Bayern's matches in the
  Bundesliga, the DFB-Pokal and the Champions League. On a goal the robot
  plays the anthem, waves its arms on the beat and runs a light show.
- **Keeps the score.** The eyes can show a scoreboard with both clubs' logos.
  The opponent's side always says 0.
- **Idles as a desk buddy.** The eyes take turns showing whatever is switched
  on: looking around and blinking, the scoreboard, the time, or the weather
  for a place of your choice.
- **Glows.** The ring in the base has six effects (robot eye, rainbow, pulse,
  steady, chase, sparkle) with a choice of colour and brightness.
- **Says happy birthday.** The first time it comes online after someone has
  entered Wi-Fi details, it plays a birthday song with a rainbow, a dance and
  confetti in its eyes. There is a button for it too.
- **Sets itself up.** With no Wi-Fi it opens its own hotspot and shows a QR
  code for it in one eye; a setup page asks for the home Wi-Fi. Once online
  it shows a QR code for the control page.

## How it works

```
 phone or computer ──▶ control page ──▶ website (Cloudflare Worker)
                                              ▲   │  commands, score,
     openligadb.de (matches) ─────────────────┤   │  time, weather
     open-meteo.com (weather, places) ────────┘   ▼
                                               robot (ESP32-C3, on the home Wi-Fi)
```

The robot opens one connection to the website and keeps it open; everything
reaches it over that. It has no clock of its own, so the website tells it the
time once a minute. The control page is behind a short code, and so are the
club logos it shows.

## Parts

| Part | Notes |
|---|---|
| ESP32-C3 SuperMini | the brain; powered and flashed over USB-C |
| 2 × GC9A01 round display, 1.28", 240 × 240 | the eyes; run on 5 V if the module has its own regulator |
| 2 × micro servo, SG90 size | the arms |
| WS2812 LED ring, 16 LEDs, 67 mm across | in the base |
| DFPlayer Mini with a microSD card | sound |
| Flat speaker, 40 mm | in the base |
| Printed body | head and torso, base, base plate, back cover, two arms |

Everything runs from the board's 5 V pin. The wiring plan:

![Wiring plan](docs/wiring.svg)

## Building one

1. **Print the parts.** `cad/robot.py` generates them; `cad/print/slice.sh`
   prepares them for an Elegoo Mars 3 Pro resin printer.
2. **Wire it up** as in the plan above. Try everything loose on the table
   before soldering.
3. **Put the songs on the SD card:** `0001.mp3` for goals, `0002.mp3`, and
   `0003.mp3` for the birthday. They are not part of this repository.
4. **Set up the website** in `site/` on a Cloudflare account, with a domain
   and two secrets.
5. **Flash the firmware** with `cargo run --release --bin robot`.
6. **Mount the arms** with the helper program, so they hang straight down at
   rest.

[AGENTS.md](AGENTS.md) has the details for each step: the tools to install,
the commands, how to watch the robot's log, how to reset it, and where in the
code to change things.

## Not included

- **Club logos.** They belong to the clubs. `tools/fetch_logos.py` downloads
  them; the firmware does not build without that step.
- **Music.** Use your own files.
- **Keys** for the robot and the control page.

## What is in here

| Folder | Contents |
|---|---|
| `src/` | Firmware, in Rust without an operating system |
| `site/` | The website: a Cloudflare Worker and the control page (in German) |
| `web/` | The Wi-Fi setup page the robot serves itself (in German) |
| `cad/` | The printable parts as a Python script |
| `docs/` | Wiring plan |
| `tools/` | Logo download, asset generation, tests |

This is a private project with no connection to FC Bayern München.

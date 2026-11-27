"""Synthesises "Happy Birthday" for brass with a crowd cheer at the end (mono WAV).
Run: python happy_birthday.py happy_birthday.wav"""
import sys
import wave

import numpy as np

RATE = 44100
rng = np.random.default_rng(28)


def brass(freq, seconds, loud=1.0):
    t = np.arange(int(RATE * seconds)) / RATE
    vibrato = 1 + 0.004 * np.sin(2 * np.pi * 5.5 * t) * np.clip(t / 0.3, 0, 1)
    phase = 2 * np.pi * freq * np.cumsum(vibrato) / RATE
    tone = sum(np.sin(n * phase) / n**1.2 for n in range(1, 9) if n * freq < 9000)
    attack = np.clip(t / 0.025, 0, 1)
    release = np.clip((seconds - t) / 0.06, 0, 1)
    sustain = 0.75 + 0.25 * np.exp(-t * 6)
    return loud * tone * attack * release * sustain


def crowd(seconds):
    n = int(RATE * seconds)
    spectrum = np.fft.rfft(rng.standard_normal(n))
    freqs = np.fft.rfftfreq(n, 1 / RATE)
    spectrum *= np.exp(-(((freqs - 1400) / 1100) ** 2))
    noise = np.fft.irfft(spectrum, n)
    noise /= np.abs(noise).max()
    t = np.arange(n) / RATE
    swell = np.clip(t / 0.8, 0, 1) * np.clip((seconds - t) / 1.5, 0, 1)
    flutter = 1 + 0.25 * np.sin(2 * np.pi * 0.9 * t) + 0.15 * np.sin(2 * np.pi * 2.3 * t + 1)
    return noise * swell * flutter


def freq(name):
    """"C5", "F#4" ... -> hertz."""
    steps = {"C": -9, "D": -7, "E": -5, "F": -4, "G": -2, "A": 0, "B": 2}
    semitone = steps[name[0]] + name.count("#") + 12 * (int(name[-1]) - 4)
    return 440.0 * 2 ** (semitone / 12)


BEAT = 0.5  # seconds per quarter note
# The tune: (note, length in beats). Three beats to the bar, two pickup notes.
tune = [
    ("G4", 0.75), ("G4", 0.25), ("A4", 1), ("G4", 1), ("C5", 1), ("B4", 2),
    ("G4", 0.75), ("G4", 0.25), ("A4", 1), ("G4", 1), ("D5", 1), ("C5", 2),
    ("G4", 0.75), ("G4", 0.25), ("G5", 1), ("E5", 1), ("C5", 1), ("B4", 1), ("A4", 2),
    ("F5", 0.75), ("F5", 0.25), ("E5", 1), ("C5", 1), ("D5", 1), ("C5", 4),
]
# The chords under it: (start beat, length, notes), counted from the first pickup.
chords = [
    (1, 3, ["C3", "E4"]), (4, 3, ["G3", "D4"]), (7, 3, ["G3", "F4"]), (10, 3, ["C3", "E4"]),
    (13, 3, ["C3", "E4"]), (16, 3, ["F3", "A3"]), (19, 2, ["C3", "E4"]), (21, 1, ["G3", "F4"]),
    (22, 4, ["C3", "G3", "E4"]),
]
length = sum(beats for _, beats in tune)
total = length * BEAT + 2.5
mix = np.zeros(int(RATE * total))


def add(sound, at_beat):
    i = int(at_beat * BEAT * RATE)
    mix[i : i + len(sound)] += sound[: len(mix) - i]


at = 0.0
for name, beats in tune:
    add(brass(freq(name), beats * BEAT * 0.94, 1.0), at)
    at += beats
for start, beats, notes in chords:
    for name in notes:
        add(brass(freq(name), beats * BEAT * 0.97, 0.3), start)
cheer_at = length - 4
add(1.1 * crowd(total - cheer_at * BEAT), cheer_at)
mix = np.tanh(mix * 0.9)
mix = mix / np.abs(mix).max() * 0.9
with wave.open(sys.argv[1], "wb") as out:
    out.setnchannels(1)
    out.setsampwidth(2)
    out.setframerate(RATE)
    out.writeframes((mix * 32767).astype(np.int16).tobytes())
print(f"{total:.1f} seconds")

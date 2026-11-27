"""Synthesises an original goal fanfare with a crowd cheer (mono WAV)."""
import sys
import wave

import numpy as np

RATE = 44100
rng = np.random.default_rng(7)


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
    spectrum *= np.exp(-(((freqs - 1400) / 1100) ** 2))  # roar centred on the mid range
    noise = np.fft.irfft(spectrum, n)
    noise /= np.abs(noise).max()
    t = np.arange(n) / RATE
    swell = np.clip(t / 0.8, 0, 1) * np.clip((seconds - t) / 1.5, 0, 1)
    flutter = 1 + 0.25 * np.sin(2 * np.pi * 0.9 * t) + 0.15 * np.sin(2 * np.pi * 2.3 * t + 1)
    return noise * swell * flutter


NOTE = {"G4": 392.0, "C5": 523.25, "E5": 659.25, "G5": 783.99, "A5": 880.0, "C6": 1046.5}
beat = 0.21
# (start beat, length in beats, notes sounding together)
score = [
    (0, 0.8, ["G4"]), (1, 0.8, ["G4"]), (2, 0.8, ["G4"]),
    (3, 2.6, ["C5", "E5"]),
    (6, 0.8, ["C5"]), (7, 0.8, ["E5"]), (8, 0.8, ["G5"]),
    (9, 2.6, ["C6", "G5", "E5"]),
    (12, 0.8, ["A5"]), (13, 0.8, ["G5"]), (14, 0.8, ["A5"]),
    (15, 9.0, ["C6", "G5", "E5", "C5"]),
]
total = 15 * beat + 9 * beat + 3.0
mix = np.zeros(int(RATE * total))
for start, length, notes in score:
    for name in notes:
        sound = brass(NOTE[name], length * beat, 1.0 / len(notes) ** 0.6)
        i = int(start * beat * RATE)
        mix[i : i + len(sound)] += sound
cheer_start = int(8.5 * beat * RATE)
cheer = crowd(total - 8.5 * beat)
mix[cheer_start : cheer_start + len(cheer)] += 1.3 * cheer
mix = np.tanh(mix * 0.9)  # gentle limiting
mix = mix / np.abs(mix).max() * 0.9
with wave.open(sys.argv[1], "wb") as out:
    out.setnchannels(1)
    out.setsampwidth(2)
    out.setframerate(RATE)
    out.writeframes((mix * 32767).astype(np.int16).tobytes())
print(f"{total:.1f} seconds")

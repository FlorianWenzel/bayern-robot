"""Draws the robot's wiring plan. Run: python3 wiring.py  (writes wiring.svg)"""

W, H = 1180, 1040
LEFT = -150  # extra room on the left for the MP3 player
out = []

RED, BLACK, ORANGE = "#d62828", "#222222", "#e07a00"
COL = {
    "scl": "#1565c0", "sda": "#2e7d32", "dc": "#e6b800", "rst": "#7b1fa2",
    "csl": "#00897b", "csr": "#d81b60", "led": "#7cb342", "s1": "#ef6c00",
    "s2": "#37474f", "rx": "#0097a7", "tx": "#795548", "spk": "#607d8b",
}


def wire(points, colour, width=3):
    d = " ".join(f"{x},{y}" for x, y in points)
    out.append(f'<polyline points="{d}" fill="none" stroke="{colour}" stroke-width="{width}" '
               f'stroke-linejoin="round" stroke-linecap="round"/>')


def dot(x, y, colour):
    out.append(f'<circle cx="{x}" cy="{y}" r="5" fill="{colour}"/>')


def text(x, y, s, size=14, anchor="middle", weight="normal", colour="#111"):
    out.append(f'<text x="{x}" y="{y}" font-size="{size}" text-anchor="{anchor}" '
               f'font-weight="{weight}" fill="{colour}">{s}</text>')


def part(x0, y0, x1, y1, title, sub=None, fill="#eef3f8"):
    out.append(f'<rect x="{x0}" y="{y0}" width="{x1 - x0}" height="{y1 - y0}" rx="10" '
               f'fill="{fill}" stroke="#44546a" stroke-width="2"/>')
    cy = (y0 + y1) / 2
    text((x0 + x1) / 2, cy + (0 if sub else 5), title, 17, weight="bold")
    if sub:
        text((x0 + x1) / 2, cy + 20, sub, 12, colour="#555")


def pin(x, y, label, side):
    """A pin on a part's edge; the label sits just inside the part."""
    out.append(f'<rect x="{x - 5}" y="{y - 5}" width="10" height="10" fill="#fff" stroke="#111" stroke-width="1.5"/>')
    if side == "top":
        text(x, y + 22, label, 12, weight="bold")
    elif side == "bottom":
        text(x, y - 13, label, 12, weight="bold")
    elif side == "left":
        text(x + 12, y + 4, label, 13, "start", "bold")
    else:
        text(x - 12, y + 4, label, 13, "end", "bold")


out.append(f'<rect x="{LEFT}" width="{W - LEFT}" height="{H}" fill="#ffffff"/>')
text((W + LEFT) / 2, 28, "Bayern robot - wiring plan", 20, weight="bold")

# Rails ---------------------------------------------------------------------
R5, RG, R3, RG2 = 60, 84, 700, 724
GX = LEFT + 24  # the GND rail runs down the left edge
wire([(338, R5), (1150, R5), (1150, R3), (160, R3)], RED, 5)
wire([(GX, RG), (1060, RG)], BLACK, 5)
wire([(GX, RG), (GX, RG2), (810, RG2)], BLACK, 5)
text(1158, R5 + 5, "5V", 14, "start", "bold", RED)
text(1070, RG + 5, "GND", 14, "start", "bold", BLACK)
text(150, R3 + 5, "5V", 14, "end", "bold", RED)
text(GX + 12, RG2 - 8, "GND", 14, "start", "bold", BLACK)

# ESP32 ----------------------------------------------------------------------
EX0, EX1, EY0, EY1 = 520, 680, 300, 620
out.append(f'<rect x="{EX0}" y="{EY0}" width="{EX1 - EX0}" height="{EY1 - EY0}" rx="8" fill="#1f3b2d" stroke="#111" stroke-width="2"/>')
out.append(f'<rect x="{(EX0 + EX1) / 2 - 22}" y="{EY0 - 12}" width="44" height="26" rx="4" fill="#bbb" stroke="#333"/>')
text((EX0 + EX1) / 2, EY0 - 18, "USB-C", 12, colour="#555")
text((EX0 + EX1) / 2, 440, "ESP32-C3", 16, weight="bold", colour="#fff")
text((EX0 + EX1) / 2, 460, "SuperMini", 14, colour="#fff")
text((EX0 + EX1) / 2, 484, "go by the", 11, colour="#cfe"); text((EX0 + EX1) / 2, 498, "labels on", 11, colour="#cfe"); text((EX0 + EX1) / 2, 512, "the board", 11, colour="#cfe")
left = ["5", "6", "7", "8", "9", "10", "20", "21"]
right = ["5V", "G", "3.3", "4", "3", "2", "1", "0"]
py = lambda i: 330 + 36 * i
for i, (l, r) in enumerate(zip(left, right)):
    for x, label, anchor in ((EX0, l, "start"), (EX1, r, "end")):
        out.append(f'<circle cx="{x}" cy="{py(i)}" r="6" fill="#d4af37" stroke="#111"/>')
        text(x + (14 if anchor == "start" else -14), py(i) + 5, label, 14, anchor, "bold", "#fff")
L = {l: py(i) for i, l in enumerate(left)}
Rr = {r: py(i) for i, r in enumerate(right)}
text(EX0 - 12, L["8"] + 4, "not used", 11, "end", colour="#888")
text(EX0 - 12, L["9"] + 4, "not used", 11, "end", colour="#888")

# Top row --------------------------------------------------------------------
TY0, TY1 = 130, 230
part(356, TY0, 500, TY1, "LED ring", "16 LEDs")
part(740, TY0, 900, TY1, "Arm servo 1")
part(940, TY0, 1120, TY1, "Arm servo 2")

for x, label, rail, colour in [
    (390, "5V", R5, RED), (440, "GND", RG, BLACK),
    (780, "red", R5, RED), (850, "brown", RG, BLACK),
    (980, "red", R5, RED), (1050, "brown", RG, BLACK),
]:
    wire([(x, TY0), (x, rail)], colour)
    dot(x, rail, colour)
    pin(x, TY0, label, "top")

# MP3 player: drawn as the module really is, seen from the side WITHOUT the
# SD card holder (the holder is underneath), turned so that the card goes in
# from the left. The pins that are used then run along the bottom edge.
MX0, MX1, MY0, MY1 = 10, 318, 130, 340
PITCH = 36
out.append(f'<rect x="{MX0}" y="{MY0}" width="{MX1 - MX0}" height="{MY1 - MY0}" rx="6" fill="#eef3f8" stroke="#44546a" stroke-width="2"/>')
out.append(f'<rect x="{MX0 - 8}" y="203" width="64" height="64" rx="3" fill="none" stroke="#44546a" stroke-width="1.5" stroke-dasharray="5 4"/>')
text(MX0 + 24, 226, "SD card", 11, colour="#555"); text(MX0 + 24, 240, "holder", 11, colour="#555"); text(MX0 + 24, 254, "underneath", 11, colour="#555")
text(MX0 + 190, 222, "MP3 player", 17, weight="bold")
text(MX0 + 190, 240, "DFPlayer Mini HW-247A", 12, colour="#555")
text(MX0 + 190, 256, "card holder facing down,", 11, colour="#555")
text(MX0 + 190, 270, "card goes in from the left", 11, colour="#555")
mp3_used_row = ["SPK_2", "GND", "SPK_1", "DAC_L", "DAC_R", "TX", "RX", "VCC"]
mp3_unused_row = ["IO_1", "GND", "IO_2", "ADKEY_1", "ADKEY_2", "USB+", "USB-", "BUSY"]
MX = {name: MX0 + 28 + PITCH * i for i, name in enumerate(mp3_used_row)}
used = {"SPK_2", "GND", "SPK_1", "TX", "RX", "VCC"}


def upright_label(x, y, label, anchor, colour, weight):
    out.append(f'<text transform="translate({x + 4},{y}) rotate(-90)" font-size="12" '
               f'text-anchor="{anchor}" font-weight="{weight}" fill="{colour}">{label}</text>')


for i, name in enumerate(mp3_unused_row):
    upright_label(MX0 + 28 + PITCH * i, MY0 + 12, name, "end", "#999", "normal")
    out.append(f'<rect x="{MX0 + 28 + PITCH * i - 4}" y="{MY0 - 4}" width="8" height="8" fill="#fff" stroke="#999" stroke-width="1.2"/>')
for name in mp3_used_row:
    wanted = name in used
    upright_label(MX[name], MY1 - 12, name, "start", "#111" if wanted else "#999", "bold" if wanted else "normal")
text((MX0 + MX1) / 2, MY0 - 12, "top row: not used", 11, colour="#888")

# Speaker
part(10, 440, 140, 520, "Speaker", fill="#f6f1e7")
wire([(MX["SPK_2"], MY1), (MX["SPK_2"], 440)], COL["spk"])
wire([(MX["SPK_1"], MY1), (MX["SPK_1"], 440)], COL["spk"])
pin(MX["SPK_2"], 440, "", "top"); pin(MX["SPK_1"], 440, "", "top")
text(75, 538, "wires either way round", 11, colour="#555")

# MP3 power
wire([(MX["VCC"], MY1), (MX["VCC"], 354), (338, 354), (338, R5)], RED); dot(338, R5, RED)
wire([(MX["GND"], MY1), (MX["GND"], 372), (GX, 372)], BLACK); dot(GX, 372, BLACK)
# MP3 data
wire([(MX["RX"], MY1), (MX["RX"], L["6"]), (EX0, L["6"])], COL["rx"])
wire([(MX["TX"], MY1), (MX["TX"], L["7"]), (EX0, L["7"])], COL["tx"])
for name in mp3_used_row:
    c = "#111" if name in used else "#999"
    out.append(f'<rect x="{MX[name] - 5}" y="{MY1 - 5}" width="10" height="10" fill="#fff" stroke="{c}" stroke-width="1.5"/>')
text(430, L["6"] - 7, "MP3 RX", 11, colour=COL["rx"]); text(430, L["7"] - 7, "MP3 TX", 11, colour=COL["tx"])
# LED data
wire([(420, TY1), (420, L["5"]), (EX0, L["5"])], COL["led"]); pin(420, TY1, "DIN", "bottom")
text(470, L["5"] - 7, "LED data", 11, colour=COL["led"])
# Servos
wire([(780, TY1), (780, Rr["4"]), (EX1, Rr["4"])], COL["s1"]); pin(780, TY1, "orange", "bottom")
wire([(1030, TY1), (1030, Rr["2"]), (EX1, Rr["2"])], COL["s2"]); pin(1030, TY1, "orange", "bottom")
text(900, Rr["2"] - 7, "servo 2 signal", 11, colour=COL["s2"])
text(900, Rr["4"] - 7, "servo 1 signal", 11, colour=COL["s1"])


# ESP power
wire([(EX1, Rr["5V"]), (706, Rr["5V"]), (706, R5)], RED); dot(706, R5, RED)
wire([(EX1, Rr["G"]), (722, Rr["G"]), (722, RG)], BLACK); dot(722, RG, BLACK)
text(EX1 + 12, Rr["3.3"] + 4, "not used", 11, "start", colour="#888")

# Displays -------------------------------------------------------------------
DY0, DY1 = 880, 990
part(120, DY0, 500, DY1, "Left eye", "round display")
part(720, DY0, 1100, DY1, "Right eye", "round display")
names = ["VCC", "GND", "SCL", "SDA", "DC", "CS", "RST"]
lx = {n: 160 + 50 * i for i, n in enumerate(names)}
rx = {n: 760 + 50 * i for i, n in enumerate(names)}
BUS = {"SCL": 754, "SDA": 778, "DC": 802, "RST": 826}
key = {"SCL": "scl", "SDA": "sda", "DC": "dc", "RST": "rst"}
for n, y in BUS.items():
    c = COL[key[n]]
    wire([(lx[n], y), (rx[n], y)], c)
    for x in (lx[n], rx[n]):
        wire([(x, DY0), (x, y)], c)
for xs in (lx, rx):
    wire([(xs["VCC"], DY0), (xs["VCC"], R3)], RED); dot(xs["VCC"], R3, RED)
    wire([(xs["GND"], DY0), (xs["GND"], RG2)], BLACK); dot(xs["GND"], RG2, BLACK)
# Buses to the ESP
for n, pinname, x in [("SCL", "0", 700), ("SDA", "1", 716), ("DC", "3", 732)]:
    c = COL[key[n]]
    wire([(EX1, Rr[pinname]), (x, Rr[pinname]), (x, BUS[n])], c); dot(x, BUS[n], c)
wire([(EX0, L["20"]), (500, L["20"]), (500, BUS["RST"])], COL["rst"]); dot(500, BUS["RST"], COL["rst"])
text(506, BUS["RST"] + 16, "RST", 11, "start", colour=COL["rst"])
text(590, BUS["SCL"] - 6, "SCL", 11, colour=COL["scl"]); text(590, BUS["SDA"] - 6, "SDA", 11, colour=COL["sda"])
text(590, BUS["DC"] - 6, "DC", 11, colour=COL["dc"])
# Chip selects: one wire per eye
wire([(lx["CS"], DY0), (lx["CS"], L["21"]), (EX0, L["21"])], COL["csl"])
text(lx["CS"] - 8, 600, "left eye CS", 11, "end", colour=COL["csl"])
wire([(rx["CS"], DY0), (rx["CS"], 850), (478, 850), (478, L["10"]), (EX0, L["10"])], COL["csr"])
text(600, 866, "right eye CS", 11, colour=COL["csr"])
for xs in (lx, rx):
    for n in names:
        pin(xs[n], DY0, n, "top")

# Notes ----------------------------------------------------------------------
out.append('<rect x="790" y="545" width="340" height="136" rx="8" fill="#fffbe6" stroke="#c9b458"/>')
for i, line in enumerate([
    "● = joint. Crossing lines without",
    "a dot do not touch.",
    "Thick lines = shared power rails.",
    "Everything runs on 5V, displays too.",
    "Unplug USB before moving any wire.",
]):
    text(804, 567 + 20 * i, line, 13, "start")

svg = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{LEFT} 0 {W - LEFT} {H}" width="{W - LEFT}" height="{H}" '
       f'font-family="Helvetica, Arial, sans-serif">' + "".join(out) + "</svg>")
open("wiring.svg", "w").write(svg)

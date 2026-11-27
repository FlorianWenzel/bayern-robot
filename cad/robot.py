"""Printable parts for the celebrating football-fan robot (red and white).

Run:  .venv/bin/python robot.py
Writes STL files and preview images to ./out

All dimensions are millimetres.

Body coordinates: looking at the robot's face, x is to the right, y is up
(y = 0 is the underside of the torso) and z points towards you. The open
back of the body is at z = 0 and the outside of the face is at z = DEPTH.

The base and its bottom plate are modelled lying flat (z up), as printed.
"""

import os

import numpy as np
import trimesh
from manifold3d import (
    CrossSection,
    FillRule,
    JoinType,
    Manifold,
    OpType,
    set_circular_segments,
)
from matplotlib.font_manager import FontProperties
from matplotlib.textpath import TextPath

set_circular_segments(96)

# --------------------------------------------------------------------------
# Parameters - measure your parts and adjust these before printing
# --------------------------------------------------------------------------

WALL = 2.5  # side walls
FACE = 3.0  # front wall
DEPTH = 32.0  # front to back of head and torso

# Torso, neck, head
TORSO_W = 66.0
TORSO_H = 44.0
NECK_W = 24.0
NECK_H = 8.0
HEAD_W = 86.0
HEAD_H = 58.0

# Eyes: two round 1.28" displays (GC9A01 modules, as sold by AZ-Delivery and
# others: datasheet outline 38 x 45.5 x 4.5 mm), tab with the pins downwards.
DISPLAY_GLASS_D = 35.0  # measured: diameter of the round glass
DISPLAY_BOARD_D = 38.0  # datasheet (measured about 37): the round circuit board
DISPLAY_T = 3.0  # measured: glass and board together
DISPLAY_BACK = 1.0  # measured: parts sticking out of the back of the board
DISPLAY_TAB_LEN = 10.0  # measured: how far the tab with the pins sticks out
DISPLAY_HOLE_SPACING = 25.0  # measured: between the two mounting holes in the tab
DISPLAY_HOLE_UP = 13.0  # measured: hole centres above the bottom edge of the head
DISPLAY_PEG_D = 1.5  # locating pegs for those holes (the holes are about 2 mm)
DISPLAY_TAB_W = 30.0  # ASSUMED from the photo: width of that tab
DISPLAY_BOARD_T = 1.6  # ASSUMED: thickness of the circuit board alone
DISPLAY_PLUG_DEPTH = 20.0  # ASSUMED: room the plugged-in wires need behind the tab
DISPLAY_WINDOW_D = 33.0  # opening in the face (the lit area is 32.4 across)
DISPLAY_FIT = 0.3  # extra radius so glass and board drop into place
EYE_DX = 20.0  # each eye's centre, left/right of the middle of the head
EYE_UP = 4.5  # eye centres above the middle of the head (room for the tab below)

LED_SIZE = 5.0  # LEDs on the base ring are 5 x 5 mm
RING_FIT = 0.3  # extra radius so the ring drops into its pocket
RING_POCKET_DEPTH = 1.2

# Base LED ring: 16-LED WS2812B ring, sunk below the top of the base under a
# thin cover ring so the LEDs are not seen directly.
BASE_RING_OD = 67.0  # measured
BASE_RING_ID = 54.0  # measured
BASE_RING_T = 4.0  # measured (3-4 mm): board, LEDs and solder points together
BASE_RING_LEDS = 16
RING_COVER_T = 1.0  # thickness of the cover ring (print it in white or clear resin)
RING_COVER_LEDGE = 1.5  # how far the cover overlaps the base either side of the ring
RING_COVER_GAP = 2.0  # space between the LEDs and the cover; filled with translucent silicone as a diffuser (about 3 mm in all)

# Shoulder servos (two, MG90S / SG90 size). Each drops into a side wall from
# outside, shaft pointing sideways, and is screwed on from outside.
SERVO_L = 22.8  # body length (standard for this servo size)
SERVO_W = 12.4  # body width
SERVO_TAB_L = 32.4  # length across the mounting tabs
SERVO_HOLE_SPACING = 27.8  # between the two mounting holes (standard)
SERVO_SHAFT_OFFSET = 5.3  # shaft centre to body centre, along the length
SERVO_TAB_TO_BOTTOM = 18.4  # top of the tabs to the bottom of the servo
SERVO_TAB_TO_TIP = 13.6  # top of the tabs to the tip of the shaft
SERVO_FIT = 0.2  # clearance per side in the cutout
SERVO_SCREW_D = 1.8  # pilot hole for the servo's self-tapping screws
SERVO_PILLAR_T = 5.0  # extra material behind the wall for the screws
SERVO_Y = 22.0  # centre of the servo body, above the underside of the torso

# Arms (two identical prints, each glued onto a servo's single-arm horn)
ARM_LEN = 26.0  # pivot to wrist
ARM_T = 4.0
HAND_R = 8.0
CLAW_SLOT = 4.0  # width of the slot in the claw
HORN_HUB_D = 7.6  # pocket for the horn's round hub
HORN_LEN = 16.0  # pivot to the centre of the horn's rounded tip
HORN_W_HUB = 6.0  # horn width near the hub
HORN_W_TIP = 4.6  # horn width at the tip
HORN_POCKET_DEPTH = 1.8
HORN_SCREW_ACCESS_D = 5.0  # hole to reach the horn screw with a screwdriver

# Base: a drum with the LED ring on top and a hollow pedestal ("legs") that
# plugs into the underside of the torso. Inside, on the bottom plate: the
# speaker facing down, and at the back the ESP32 with the MP3 player on a
# shelf above it, both reachable through a panel in the back.
BASE_R = BASE_RING_OD / 2 + 5.5
BASE_H = 36.0
BASE_TOP_T = RING_COVER_T + 0.1 + RING_COVER_GAP + BASE_RING_T + 1.4  # top, under the ring
PED_W = 34.0
PED_D = 22.0
PED_H = 18.0
SOCKET_W = 29.0  # opening in the underside of the torso
SOCKET_D = 17.0
SPIGOT_H = 4.0
SPIGOT_T = 1.6
BAY_W = 24.6  # space between the two walls that hold the boards
BAY_HALF_NOTCH = 13.0  # half the width of the opening in the back of the drum
PANEL_Y = BASE_R - 4.8  # inside face of the back panel; the boards end here
ESP_BAY_H = 12.5  # room under the shelf for the ESP32, its pins pointing up
SHELF_T = 1.6
ESP_L, ESP_W = 22.5, 18.0  # ESP32-C3 SuperMini
ESP_H = 10.0  # ASSUMED: board with its header pins
USB_W = 13.0  # opening for the USB-C plug
USB_H = 8.2
PLAYER_L, PLAYER_W, PLAYER_H = 21.0, 22.0, 10.0  # measured: MP3 player with its pins.
# It lies upside down on the shelf: SD slot underneath, pins pointing up.
SD_W = 15.0  # opening for the SD card
SD_H = 8.5
SPEAKER_D = 40.0  # measured: round, flat speaker
SPEAKER_DEPTH = 7.0  # measured about 6 mm, plus its solder points
SPEAKER_Y = -12.0  # speaker centre, in front of the middle of the base
FOOT_H = 2.5  # feet, so sound can get out underneath

# Football theme. Raised and engraved details are there to be painted.
JERSEY_NUMBER = "10"  # engraved on the back
JERSEY_NAME = "WENZEL"  # optional, engraved above the number
NUMBER_H = 22.0
NAME_H = 6.0
RELIEF = 1.5  # how far the scarf stands proud
GROOVE_W = 0.6
GROOVE_D = 0.5
SCARF_TAIL_X = -10.0  # the scarf's hanging end, left/right of the middle
SCARF_TAIL_W = 9.0
SCARF_TAIL_LEN = 22.0
EMBLEM_D = 22.0  # chest badge: the club logo in relief
EMBLEM_X = 14.5
EMBLEM_Y = TORSO_H - 14.0
EMBLEM_BASE = 0.6  # how far the badge stands proud of the chest
EMBLEM_RELIEF = 0.4  # how far the logo's white parts stand proud of the badge
EMBLEM_IMAGE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "assets", "bayern-munchen-700.png")
# Spinning scarf: the robot's right arm (on the left as you look at it) is
# fixed, raised beside the head, and holds a second, continuous-rotation
# servo of the same size with its shaft pointing up. A scarf ring on that
# servo's horn spins above the head.
SPIN_X = 54.5  # spin axis, left/right of the middle of the body
SPIN_CLEARANCE = 2.0  # gap between the top of the head and the ring
SPIN_WRIST_H = 10.0  # height of the frame that holds the spin servo
SPIN_ARM_T = 3.5  # thickness of the upright arm
SPIN_ARM_HALF_W = 10.0  # half its width, front to back
SCARF_RING_R = 32.0  # radius the scarf spirals out to
SCARF_SPIRAL_DEG = 570.0  # how far round the scarf spirals (360 = one turn)
SCARF_RING_H = 7.0  # width of the scarf (it stands on edge)
SCARF_RING_T = 2.0  # thickness of the scarf
SCARF_RIPPLE = 1.2  # how much the scarf ripples up and down
FLAG_POLE_TOP = 62.0  # top of the flag pole, measured from the shoulder pivot
FLAG_W = 30.0
FLAG_H = 20.0
BALL_R = 7.5  # football that sits on the base at the robot's feet
BALL_FLAT = 1.2  # how much is sliced off the bottom so it stands
BALL_SEAT_DEPTH = 0.6

# Push-in covers (back of the body, bottom of the base)
COVER_T = 2.0
LIP_H = 4.0
LIP_T = 1.6
LIP_FIT = 0.2  # gap between lip and wall; raise if too tight

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "out")

HEAD_Y = TORSO_H + NECK_H + HEAD_H / 2  # centre of the head
MID_Z = DEPTH / 2
SHELF_TOP = ESP_BAY_H + SHELF_T
NOTCH_TOP = BASE_H - BASE_TOP_T - 0.1
DISPLAY_HOLE_Y = TORSO_H + NECK_H + DISPLAY_HOLE_UP
SHAFT_Y = SERVO_Y + SERVO_SHAFT_OFFSET  # shoulder pivot height
# Radius of the ball where it meets the top of the base (it widens above its flat)
BALL_SEAT_R = (BALL_R**2 - (BALL_R - BALL_FLAT - BALL_SEAT_DEPTH) ** 2) ** 0.5 + 0.2
BALL_POS = PED_D / 2 + BALL_R + 0.5  # ball centre, in front of the pedestal
EYE_Y = HEAD_Y + EYE_UP
DISPLAY_GLASS_T = DISPLAY_T - DISPLAY_BOARD_T  # how far the glass stands off the board
DISPLAY_BACK_Z = DEPTH - FACE - DISPLAY_BOARD_T  # back of a display's board
HEAD_TOP = TORSO_H + NECK_H + HEAD_H
SPIN_HUB_Y = HEAD_TOP + SPIN_CLEARANCE  # underside of the scarf ring
SPIN_TAB_Y = SPIN_HUB_Y + 1.0 - SERVO_TAB_TO_TIP  # top of the spin servo's tabs
SPIN_Z = MID_Z + SERVO_SHAFT_OFFSET  # spin axis, front to back
HAND_Y = ARM_LEN + HAND_R - 2  # centre of the claw, from the pivot
ARM_X = TORSO_W / 2 + SERVO_TAB_TO_TIP + 0.8 - HORN_POCKET_DEPTH  # inner face of an arm


# --------------------------------------------------------------------------
# Helpers
# --------------------------------------------------------------------------


def rounded_rect(w, h, r, x=0.0, y=0.0):
    return (
        CrossSection.square([w - 2 * r, h - 2 * r], center=True)
        .offset(r, JoinType.Round)
        .translate([x, y])
    )


def circle(r, x=0.0, y=0.0):
    return CrossSection.circle(r).translate([x, y])


def box(x0, x1, y0, y1, z0, z1):
    return Manifold.cube([x1 - x0, y1 - y0, z1 - z0]).translate([x0, y0, z0])


def cyl(r, z0, z1, x=0.0, y=0.0):
    return Manifold.cylinder(z1 - z0, r).translate([x, y, z0])


def prism(section, z0, z1):
    return Manifold.extrude(section, z1 - z0).translate([0, 0, z0])


def remap(part, x_axis, y_axis, z_axis, origin=(0, 0, 0)):
    """Place a part by saying where its x, y and z axes should point."""
    return part.transform(np.column_stack([x_axis, y_axis, z_axis, origin]).astype(float))


def text_section(text, height):
    """Bold text as a 2D shape, `height` mm tall, centred on the origin."""
    path = TextPath((0, 0), text, size=10, prop=FontProperties(family="DejaVu Sans", weight="bold"))
    section = CrossSection([poly[:-1] for poly in path.to_polygons()], FillRule.EvenOdd)
    x0, y0, x1, y1 = section.bounds()
    return section.translate([-(x0 + x1) / 2, -(y0 + y1) / 2]).scale(
        [height / (y1 - y0)] * 2
    )


def body_outline():
    torso = rounded_rect(TORSO_W, TORSO_H, 6, 0, TORSO_H / 2)
    neck = CrossSection.square([NECK_W, NECK_H + 8], center=True).translate(
        [0, TORSO_H + NECK_H / 2]
    )
    head = rounded_rect(HEAD_W, HEAD_H, 10, 0, HEAD_Y)
    return torso + neck + head


# --------------------------------------------------------------------------
# Parts
# --------------------------------------------------------------------------


def scarf():
    """Fan scarf in relief: a band round the neck and one end hanging down
    the chest, with grooves that divide it into blocks to paint."""
    y0, y1 = TORSO_H, TORSO_H + NECK_H
    half = NECK_W / 2 + RELIEF
    front = DEPTH + RELIEF
    part = box(-half, half, y0, y1, DEPTH - 0.01, front)
    side = box(NECK_W / 2 - 0.01, half, y0, y1, 0, front)
    part += side + side.mirror([1, 0, 0])
    tail_x0 = SCARF_TAIL_X - SCARF_TAIL_W / 2
    tail_x1 = SCARF_TAIL_X + SCARF_TAIL_W / 2
    tail_y0 = y0 - SCARF_TAIL_LEN
    part += box(tail_x0, tail_x1, tail_y0, y0 + 0.01, DEPTH - 0.01, front)

    cut = Manifold()
    x = -half + 4.0
    while x < half - 1:  # blocks along the neck band
        cut += box(x - GROOVE_W / 2, x + GROOVE_W / 2, y0 - 1, y1 + 1, front - GROOVE_D, front + 1)
        x += 4.0
    y = tail_y0 + 6.0
    while y < y0 + 0.1:  # blocks down the hanging end
        cut += box(tail_x0 - 1, tail_x1 + 1, y - GROOVE_W / 2, y + GROOVE_W / 2, front - GROOVE_D, front + 1)
        y += 4.0
    for i in range(1, 4):  # fringe
        x = tail_x0 + i * SCARF_TAIL_W / 4
        cut += box(x - GROOVE_W / 2, x + GROOVE_W / 2, tail_y0 - 1, tail_y0 + 2.5, DEPTH, front + 1)
    return part - cut


def scarf_back():
    """The part of the scarf that is on the back cover."""
    y0, y1 = TORSO_H, TORSO_H + NECK_H
    half = NECK_W / 2 + RELIEF
    part = box(-half, half, y0, y1, -COVER_T - RELIEF, -COVER_T + 0.01)
    side = box(NECK_W / 2 - 0.01, half, y0, y1, -COVER_T - RELIEF, 0)
    return part + side + side.mirror([1, 0, 0])


def logo_shapes():
    """The club logo traced from the picture, as outlines in mm centred on
    the origin and EMBLEM_D across: the whole disc, and the white, red and
    blue areas."""
    import contourpy
    from PIL import Image

    rgba = np.asarray(Image.open(EMBLEM_IMAGE).convert("RGBA"), dtype=float) / 255
    rgba = np.pad(rgba, ((3, 3), (3, 3), (0, 0)))  # so outlines close at the picture's edge
    r, g, b, alpha = (rgba[..., i] for i in range(4))
    fields = {
        "disc": alpha,
        "white": alpha * np.minimum(np.minimum(r, g), b),
        "red": alpha * np.clip(r - np.maximum(g, b), 0, 1) / 0.7,
        "blue": alpha * np.clip(b - r, 0, 1) / 0.7,
    }
    size = rgba.shape[0]
    scale = EMBLEM_D / (size - 6)
    shapes = {}
    for name, field in fields.items():
        loops = contourpy.contour_generator(z=field).lines(0.5)
        loops = [
            np.column_stack([(l[:, 0] - (size - 1) / 2) * scale, ((size - 1) / 2 - l[:, 1]) * scale])
            for l in loops if len(l) > 3
        ]
        shapes[name] = CrossSection(loops, FillRule.EvenOdd).simplify(0.01)
    return shapes


def emblem_layers():
    """The chest badge in its paint colours: a disc, with everything that is
    white in the logo (letters, rings, white diamonds) standing proud of it.
    Red and blue are thin skins on the disc, only there to colour previews."""
    shapes = logo_shapes()
    base_top = DEPTH + EMBLEM_BASE
    layers = {
        "disc": prism(shapes["disc"], DEPTH - 0.01, base_top),
        "white": prism(shapes["white"], base_top - 0.01, base_top + EMBLEM_RELIEF),
        "red": prism(shapes["red"], base_top - 0.01, base_top + 0.03),
        "blue": prism(shapes["blue"], base_top - 0.01, base_top + 0.03),
    }
    return {k: v.translate([EMBLEM_X, EMBLEM_Y, 0]) for k, v in layers.items()}


def emblem():
    """Round chest badge: the FC Bayern logo in relief."""
    layers = emblem_layers()
    return layers["disc"] + layers["white"]


def body():
    return body_shell() + scarf() + emblem()


def body_shell():
    outer = body_outline()
    inner = outer.offset(-WALL, JoinType.Round)
    shell = prism(outer, 0, DEPTH) - prism(inner, -1, DEPTH - FACE)

    # Eyes: for each display a round window, a pocket the glass sits in,
    # and a low wall round the circuit board that keeps it centred. The
    # wall is open at the bottom, where the tab with the pins is.
    inner_face = DEPTH - FACE
    board_r = DISPLAY_BOARD_D / 2 + DISPLAY_FIT
    wall = cyl(board_r + 1.6, inner_face - 2.5, inner_face + 0.01) - cyl(
        board_r, inner_face - 3, inner_face + 1
    )
    wall -= box(
        -DISPLAY_TAB_W / 2 - 0.5, DISPLAY_TAB_W / 2 + 0.5,
        -board_r - 3, -board_r + 7.5,
        inner_face - 3, inner_face + 1,
    )
    opening = cyl(DISPLAY_WINDOW_D / 2, inner_face - 1, DEPTH + 1)
    opening += cyl(
        DISPLAY_GLASS_D / 2 + DISPLAY_FIT, inner_face - 1, inner_face + DISPLAY_GLASS_T
    )
    # Relief under the tab: the display's folded ribbon cable and the solder
    # joints of the pin header stick out on the front there.
    opening += box(
        -DISPLAY_TAB_W / 2 - 0.5, DISPLAY_TAB_W / 2 + 0.5,
        -DISPLAY_BOARD_D / 2 - DISPLAY_TAB_LEN - 0.5, -10.0,
        inner_face - 1, inner_face + DISPLAY_GLASS_T,
    )
    for side in (-1, 1):
        shell += wall.translate([side * EYE_DX, EYE_Y, 0])
    for side in (-1, 1):
        shell -= opening.translate([side * EYE_DX, EYE_Y, 0])
    # Pegs for the two mounting holes in each display's tab: a pad the tab
    # rests on, and a pin through the hole.
    for side in (-1, 1):
        for hole in (-1, 1):
            x = side * EYE_DX + hole * DISPLAY_HOLE_SPACING / 2
            shell += cyl(1.9, inner_face - 0.01, inner_face + DISPLAY_GLASS_T + 0.01, x, DISPLAY_HOLE_Y)
            shell += cyl(
                DISPLAY_PEG_D / 2, inner_face - DISPLAY_BOARD_T - 1.2, inner_face + 0.01,
                x, DISPLAY_HOLE_Y,
            )

    # Shoulders: a cutout in each side wall for the servo body, with thicker
    # blocks above and below it for the mounting screws.
    half_l = SERVO_L / 2 + SERVO_FIT
    half_w = SERVO_W / 2 + SERVO_FIT
    half_tab = SERVO_TAB_L / 2 + 0.4
    wall_in = TORSO_W / 2 - WALL
    right = Manifold()
    right_cut = box(
        wall_in - SERVO_PILLAR_T - 1, TORSO_W / 2 + 1,
        SERVO_Y - half_l, SERVO_Y + half_l,
        MID_Z - half_w, MID_Z + half_w,
    )
    for end in (-1, 1):
        y0, y1 = sorted((SERVO_Y + end * half_l, SERVO_Y + end * half_tab))
        right += box(
            wall_in - SERVO_PILLAR_T, wall_in + 0.01, y0, y1,
            MID_Z - half_w, DEPTH - FACE + 0.01,
        )
        hole = cyl(SERVO_SCREW_D / 2, wall_in - SERVO_PILLAR_T - 1, TORSO_W / 2 + 1)
        right_cut += remap(
            hole, (0, 0, -1), (0, 1, 0), (1, 0, 0),
            (0, SERVO_Y + end * SERVO_HOLE_SPACING / 2, MID_Z),
        )
    shell = shell + right + right.mirror([1, 0, 0])
    shell = shell - right_cut - right_cut.mirror([1, 0, 0])

    # Socket in the underside of the torso for the base's pedestal.
    shell -= box(
        -SOCKET_W / 2, SOCKET_W / 2, -1, WALL + 1,
        MID_Z - SOCKET_D / 2, MID_Z + SOCKET_D / 2,
    )
    return shell


def head_fit_test():
    """The front few millimetres of the head only: a quick, cheap print to
    check that the displays drop into their seats before printing the body."""
    front_slice = box(
        -HEAD_W, HEAD_W, TORSO_H + NECK_H, HEAD_TOP + 1, DEPTH - FACE - 3.5, DEPTH + 5
    )
    return body_shell() ^ front_slice


def servo_fit_test():
    """One shoulder only: a small print to check that a servo drops into its
    opening and its screw holes line up, before printing the body."""
    wall_in = TORSO_W / 2 - WALL
    piece = box(
        wall_in - SERVO_PILLAR_T - 0.5, TORSO_W / 2 + 1,
        SERVO_Y - SERVO_TAB_L / 2 - 3, SERVO_Y + SERVO_TAB_L / 2 + 3,
        MID_Z - SERVO_W / 2 - 4, MID_Z + SERVO_W / 2 + 4,
    )
    return body_shell() ^ piece


def servo_coupon(body_length, hole_spacing, dots):
    """A piece of torso wall with one servo opening, for trying a servo in.
    Lying flat: the outside of the wall is underneath (z = 0). `dots` small
    dimples on the outside tell the variants apart."""
    half_l = body_length / 2 + SERVO_FIT
    half_w = SERVO_W / 2 + SERVO_FIT
    half_tab = SERVO_TAB_L / 2 + 0.4
    edge_x, edge_y = half_tab + 3, half_w + 4
    part = box(-edge_x, edge_x, -edge_y, edge_y, 0, WALL)
    for end in (-1, 1):
        x0, x1 = sorted((end * half_l, end * half_tab))
        part += box(x0, x1, -half_w, half_w, WALL - 0.01, WALL + SERVO_PILLAR_T)
        part -= cyl(SERVO_SCREW_D / 2, -1, WALL + SERVO_PILLAR_T + 1, end * hole_spacing / 2, 0)
    part -= box(-half_l, half_l, -half_w, half_w, -1, WALL + SERVO_PILLAR_T + 1)
    for i in range(dots):
        part -= cyl(1.0, -1, 0.8, -edge_x + 2.5 + 3.5 * i, edge_y - 2.2)
    return part


def servo_fit_pair():
    """Two servo test pieces in one print: one dot = standard size (22.8 mm
    body, holes 27.8 mm apart), two dots = the larger measured size (23.4 mm
    body, holes 27.6 mm apart)."""
    shift = SERVO_W / 2 + SERVO_FIT + 4 + 1.5
    standard = servo_coupon(SERVO_L, SERVO_HOLE_SPACING, 1).translate([0, shift, 0])
    larger = servo_coupon(23.4, 27.6, 2).translate([0, -shift, 0])
    return standard + larger


def back_cover():
    """Plate that closes the back of the body, with a push-in lip.

    Modelled in place: the plate is behind the body (z < 0), lip inside it.
    """
    outer = body_outline()
    lip_outer = outer.offset(-(WALL + LIP_FIT), JoinType.Round)
    lip_inner = outer.offset(-(WALL + LIP_FIT + LIP_T), JoinType.Round)
    part = prism(outer, -COVER_T, 0) + prism(lip_outer - lip_inner, -0.01, LIP_H)
    part += scarf_back()

    # A post behind each eye stops the display falling back out of its
    # pocket. It ends just short of the board; a bit of foam tape fills the gap.
    for side in (-1, 1):
        part += cyl(3.0, -0.01, DISPLAY_BACK_Z - DISPLAY_BACK - 0.5, side * EYE_DX, EYE_Y + 9)

    # Jersey number (and optional name), mirrored so it reads from behind.
    number_y = TORSO_H / 2 - (3.5 if JERSEY_NAME else 0)
    text = text_section(JERSEY_NUMBER, NUMBER_H).translate([0, number_y])
    if JERSEY_NAME:
        text += text_section(JERSEY_NAME, NAME_H).translate([0, number_y + NUMBER_H / 2 + 2.5 + NAME_H / 2])
    part -= prism(text.mirror([1, 0]), -COVER_T - 1, -COVER_T + GROOVE_D + 0.2)
    return part


def ball():
    """Football with engraved seams, flat underneath. Flat face at z = 0."""
    phi = (1 + 5**0.5) / 2
    seeds = [(0, 1, 3 * phi), (1, 2 + phi, 2 * phi), (phi, 2, 2 * phi + 1)]
    points = set()
    for a, b, c in seeds:
        for sa in (-1, 1):
            for sb in (-1, 1):
                for sc in (-1, 1):
                    v = (sa * a, sb * b, sc * c)
                    for shift in range(3):  # even permutations
                        points.add(tuple(round(v[(i + shift) % 3], 6) for i in range(3)))
    points = np.array(sorted(points))  # the 60 corners of a football, edge length 2
    scale = BALL_R / np.linalg.norm(points[0])
    seams = []
    for i in range(len(points)):
        for j in range(i + 1, len(points)):
            if abs(np.linalg.norm(points[i] - points[j]) - 2) < 1e-3:
                a, b = points[i] * scale, points[j] * scale
                along = (b - a) / np.linalg.norm(b - a)
                helper = np.array([1.0, 0, 0]) if abs(along[0]) < 0.9 else np.array([0, 1.0, 0])
                u = np.cross(along, helper)
                u /= np.linalg.norm(u)
                rod = Manifold.cylinder(np.linalg.norm(b - a) + 0.4, 0.4, circular_segments=12)
                seams.append(remap(rod, u, np.cross(along, u), along, a - 0.2 * along))
    part = Manifold.sphere(BALL_R, 96) - Manifold.batch_boolean(seams, OpType.Add)
    part -= box(-BALL_R, BALL_R, -BALL_R, BALL_R, -BALL_R - 1, -BALL_R + BALL_FLAT)
    return part.translate([0, 0, BALL_R - BALL_FLAT])


def arm():
    """Arm with a claw hand. Pivot at the origin, pointing along +y.

    The back (z = 0) has a pocket that fits over the servo's single-arm horn.
    The outline is symmetric, so the same print works for both sides. The
    slot in the claw holds the flag or the scarf.
    """
    outline = CrossSection.batch_hull([circle(6.0), circle(4.5, 0, ARM_LEN)])
    outline += circle(HAND_R, 0, HAND_Y)
    outline -= CrossSection.square([CLAW_SLOT, HAND_R + 2]).translate(
        [-CLAW_SLOT / 2, HAND_Y + 1]
    )
    part = prism(outline, 0, ARM_T)

    pocket = circle(HORN_HUB_D / 2) + CrossSection.batch_hull(
        [circle(HORN_W_HUB / 2), circle(HORN_W_TIP / 2, 0, HORN_LEN)]
    )
    part -= prism(pocket, -1, HORN_POCKET_DEPTH)
    part -= cyl(HORN_SCREW_ACCESS_D / 2, -1, ARM_T + 1)
    return part


def wavy_band(length, width, thickness, amplitude, wavelength, stripe):
    """A rippling strip of cloth, as a solid.

    Returned flat: x runs along the strip (0..length), y across it
    (0..width); it ripples up and down in z. Both faces have grooves every
    `stripe` mm along x, dividing it into blocks to paint.
    """
    xs = np.linspace(0, length, 120)
    mid = amplitude * np.sin(2 * np.pi * xs / wavelength)
    top = np.column_stack([xs, mid + thickness / 2])
    bottom = np.column_stack([xs, mid - thickness / 2])[::-1]
    profile = CrossSection([np.vstack([top, bottom])], FillRule.NonZero)
    x = stripe
    while x < length - 1:
        z = amplitude * np.sin(2 * np.pi * x / wavelength)
        for face in (1, -1):
            profile -= CrossSection.square([GROOVE_W, GROOVE_D * 2], center=True).translate(
                [x, z + face * thickness / 2]
            )
        x += stripe
    # The profile is drawn in (x, z); extrude it across the strip's width.
    return remap(prism(profile, 0, width), (1, 0, 0), (0, 0, 1), (0, -1, 0), (0, width, 0))


def claw_grip(y_end):
    """Bar that fills the claw's slot (glue it in), reaching up to y_end."""
    half = CLAW_SLOT / 2 - 0.1
    return box(-half, half, HAND_Y + 1.2, y_end, 0, ARM_T)


def flag():
    """Flag on a pole, held in the claw. Modelled in the arm's coordinates:
    y along the arm, z outwards (away from the head), x front to back."""
    part = claw_grip(FLAG_POLE_TOP)
    part += Manifold.sphere(2.6, 32).translate([0, FLAG_POLE_TOP, ARM_T / 2])
    cloth = wavy_band(FLAG_W, FLAG_H, 1.6, 1.4, 16.0, 6.0)
    # strip x -> outwards, strip y -> along the arm, ripple -> front to back
    part += remap(cloth, (0, 0, 1), (0, 1, 0), (-1, 0, 0), (0, FLAG_POLE_TOP - FLAG_H, ARM_T / 2))
    return part


def spinner_arm():
    """Fixed raised arm that holds the spin servo. Modelled in place on the
    +x side; mirror it for the other side.

    A plate screws over the shoulder cutout in the torso (using the same two
    screw holes a shoulder servo would), a beam and an upright carry a frame
    beside the head, and the spin servo drops into the frame from above.
    """
    wall_out = TORSO_W / 2
    half_w = SPIN_ARM_HALF_W
    servo_half_w = SERVO_W / 2 + SERVO_FIT
    servo_half_l = SERVO_L / 2 + SERVO_FIT
    frame_top = SPIN_TAB_Y - 2.5  # the servo's tabs rest here
    frame_bottom = frame_top - SPIN_WRIST_H
    arm_x1 = SPIN_X - servo_half_w  # outer face of the upright
    arm_x0 = arm_x1 - SPIN_ARM_T

    # Plate over the cutout, with a plug that locates it in the cutout.
    part = box(wall_out, wall_out + 3, SERVO_Y - 17, SERVO_Y + 17, MID_Z - half_w, MID_Z + half_w)
    part += box(
        wall_out - WALL, wall_out + 0.01,
        SERVO_Y - SERVO_L / 2, SERVO_Y + SERVO_L / 2,
        MID_Z - SERVO_W / 2, MID_Z + SERVO_W / 2,
    )
    # Beam out from the shoulder, upright beside the head.
    part += box(wall_out + 2.99, arm_x1, SERVO_Y - 7, SERVO_Y + 7, MID_Z - half_w, MID_Z + half_w)
    part += box(arm_x0, arm_x1, SERVO_Y - 7, frame_bottom + 0.01, MID_Z - half_w, MID_Z + half_w)
    # Frame round the spin servo.
    frame_half_l = SERVO_TAB_L / 2 + 0.4
    part += box(
        arm_x0, SPIN_X + servo_half_w + SPIN_ARM_T, frame_bottom, frame_top,
        MID_Z - frame_half_l, MID_Z + frame_half_l,
    )
    part -= box(
        SPIN_X - servo_half_w, SPIN_X + servo_half_w, frame_bottom - 1, frame_top + 1,
        MID_Z - servo_half_l, MID_Z + servo_half_l,
    )

    for end in (-1, 1):
        # Pilot holes for the spin servo's screws, down into the frame.
        hole = cyl(SERVO_SCREW_D / 2, -8, 1)
        part -= remap(
            hole, (1, 0, 0), (0, 0, -1), (0, 1, 0),
            (SPIN_X, frame_top, MID_Z + end * SERVO_HOLE_SPACING / 2),
        )
        # Clearance holes for the screws into the torso, and holes through
        # the upright so a screwdriver can reach them.
        y = SERVO_Y + end * SERVO_HOLE_SPACING / 2
        part -= remap(cyl(1.2, wall_out - 1, wall_out + 4), (0, 0, -1), (0, 1, 0), (1, 0, 0), (0, y, MID_Z))
        part -= remap(cyl(2.6, arm_x0 - 1, arm_x1 + 1), (0, 0, -1), (0, 1, 0), (1, 0, 0), (0, y, MID_Z))
    # Slot for the spin servo's cable into the torso, just above the beam.
    part -= box(wall_out - WALL - 1, wall_out + 4, SERVO_Y + 7.5, SERVO_Y + 10.7, MID_Z - 4.5, MID_Z + 4.5)
    return part


def scarf_spiral():
    """Scarf whirled round: a striped band that spirals out from the hand,
    rippling like cloth, with a fringe at its free end. The hub it starts
    from has the pocket for the spin servo's single-arm horn. Lying flat, z up.
    """
    turns = np.radians(SCARF_SPIRAL_DEG)
    r0, r1 = 5.0, SCARF_RING_R

    def radius(theta):
        return r0 + (r1 - r0) * theta / turns

    thetas = np.linspace(0, turns, 400)
    centre = np.column_stack([radius(thetas) * np.cos(thetas), radius(thetas) * np.sin(thetas)])
    tangent = np.gradient(centre, axis=0)
    tangent /= np.linalg.norm(tangent, axis=1)[:, None]
    normal = np.column_stack([tangent[:, 1], -tangent[:, 0]])  # points outwards
    outer = centre + normal * SCARF_RING_T / 2
    inner = centre - normal * SCARF_RING_T / 2
    band = prism(CrossSection([np.vstack([outer, inner[::-1]])], FillRule.NonZero), 0, SCARF_RING_H)

    # Grooves on both faces every 8 mm along the scarf: blocks to paint.
    steps = np.linalg.norm(np.diff(centre, axis=0), axis=1)
    along = np.concatenate([[0], np.cumsum(steps)])
    for distance in np.arange(14.0, along[-1] - 5, 8.0):
        i = int(np.searchsorted(along, distance))
        angle = np.degrees(np.arctan2(normal[i, 1], normal[i, 0]))
        for face in (1, -1):
            cut = box(
                SCARF_RING_T / 2 - GROOVE_D, SCARF_RING_T / 2 + 1,
                -GROOVE_W / 2, GROOVE_W / 2, -1, SCARF_RING_H + 1,
            )
            if face < 0:
                cut = cut.mirror([1, 0, 0])
            band -= cut.rotate([0, 0, angle]).translate([centre[i, 0], centre[i, 1], 0])
    # Fringe: slits along the last few millimetres of the free end.
    end_angle = np.degrees(np.arctan2(tangent[-1, 1], tangent[-1, 0]))
    for k in range(1, 4):
        z = k * SCARF_RING_H / 4
        slit = box(-4.0, 1.0, -SCARF_RING_T, SCARF_RING_T, z - GROOVE_W / 2, z + GROOVE_W / 2)
        band -= slit.rotate([0, 0, end_angle]).translate([centre[-1, 0], centre[-1, 1], 0])

    # Ripple the cloth up and down, more towards the free end.
    def ripple(points):
        r = np.hypot(points[:, 0], points[:, 1])
        phase = np.arctan2(points[:, 1], points[:, 0]) * 3 + r * 0.25
        lift = SCARF_RIPPLE * (1 + np.sin(phase) * np.clip((r - 8) / 10, 0, 1))
        return np.column_stack([points[:, 0], points[:, 1], points[:, 2] + lift])

    part = band.warp_batch(ripple)

    # Hub: carries the pocket for the horn; the scarf starts from it.
    spoke = circle(6.0) + CrossSection.batch_hull([circle(4.3), circle(4.3, 19, 0)])
    part += prism(spoke, 0, ARM_T - 0.6)

    pocket = circle(HORN_HUB_D / 2) + CrossSection.batch_hull(
        [circle(HORN_W_HUB / 2), circle(HORN_W_TIP / 2, HORN_LEN, 0)]
    )
    part -= prism(pocket, -1, HORN_POCKET_DEPTH)
    part -= cyl(HORN_SCREW_ACCESS_D / 2, -1, ARM_T + 1)
    return part


def base():
    """Drum with the LED ring sunk into its top and a hollow pedestal.
    Lying flat, z up; +y is the back of the robot."""
    top = BASE_H
    part = cyl(BASE_R, 0, top)
    part -= cyl(BASE_R - WALL, -1, top - BASE_TOP_T)
    part -= cyl(22.0, -1, top - WALL)  # the middle needs no thick top

    # Channel for the LED ring, with a ledge either side for the cover ring.
    cover_seat = RING_COVER_T + 0.1
    part -= cyl(BASE_RING_OD / 2 + RING_COVER_LEDGE + 0.2, top - cover_seat, top + 1) - cyl(
        BASE_RING_ID / 2 - RING_COVER_LEDGE - 0.2, top - 2, top + 2
    )
    ring_floor = top - cover_seat - RING_COVER_GAP - BASE_RING_T
    part -= cyl(BASE_RING_OD / 2 + RING_FIT, ring_floor, top + 1) - cyl(
        BASE_RING_ID / 2 - RING_FIT, ring_floor - 1, top + 2
    )
    # Slot at the back for the ring's wires.
    ring_mid = (BASE_RING_OD + BASE_RING_ID) / 4
    part -= box(-4, 4, ring_mid - 1.5, ring_mid + 1.5, top - BASE_TOP_T - 1, ring_floor + 1)

    # Pedestal with a spigot that plugs into the torso; hollow for the wires.
    spigot_w = SOCKET_W - 2 * LIP_FIT
    spigot_d = SOCKET_D - 2 * LIP_FIT
    part += prism(rounded_rect(PED_W, PED_D, 4), top - 0.01, top + PED_H)
    part += prism(
        rounded_rect(spigot_w, spigot_d, 1.5), top + PED_H - 0.01, top + PED_H + SPIGOT_H
    )
    part -= prism(
        rounded_rect(spigot_w - 2 * SPIGOT_T, spigot_d - 2 * SPIGOT_T, 1.0),
        top - WALL - 1, top + PED_H + SPIGOT_H + 1,
    )

    # Shallow seat for the football, in front of the pedestal.
    part -= cyl(BALL_SEAT_R, top - BALL_SEAT_DEPTH, top + 1, 0, -BALL_POS)

    # Opening in the back; the bottom plate's back panel fills it.
    part -= box(-BAY_HALF_NOTCH, BAY_HALF_NOTCH, PANEL_Y - 0.2, BASE_R + 1, -1, NOTCH_TOP)
    return part


def ring_cover():
    """Thin ring that lies over the LEDs, flush with the top of the base."""
    return cyl(BASE_RING_OD / 2 + RING_COVER_LEDGE, 0, RING_COVER_T) - cyl(
        BASE_RING_ID / 2 - RING_COVER_LEDGE, -1, RING_COVER_T + 1
    )


def base_plate():
    """Bottom plate of the base, carrying all the electronics. Sits below the
    base (z < 0) with everything else standing on it.

    At the back: a panel that closes the opening in the drum, with a hole for
    the USB-C plug low down and one for the SD card above it. Behind the
    panel, two walls hold the ESP32 on the plate and the MP3 player on a
    shelf above it (fix both with double-sided tape). In front: a collar for
    the speaker, which faces down through a grille.
    """
    part = cyl(BASE_R, -COVER_T, 0)
    lip_r = BASE_R - WALL - LIP_FIT
    lip = cyl(lip_r, -0.01, LIP_H) - cyl(lip_r - LIP_T, -1, LIP_H + 1)
    part += lip - box(-BAY_W / 2 - 2.5, BAY_W / 2 + 2.5, 0, BASE_R, -1, LIP_H + 1)

    # Walls and shelf for the two boards.
    wall_y1 = ((lip_r - 0.2) ** 2 - (BAY_W / 2 + 2) ** 2) ** 0.5
    for side in (-1, 1):
        x0, x1 = sorted((side * BAY_W / 2, side * (BAY_W / 2 + 2)))
        part += box(x0, x1, 8, wall_y1, -0.01, SHELF_TOP + 4)
    part += box(-BAY_W / 2 - 0.01, BAY_W / 2 + 0.01, PANEL_Y - 22, PANEL_Y + 0.01, ESP_BAY_H, SHELF_TOP)

    # Back panel: flat inside, round outside like the drum.
    half = BAY_HALF_NOTCH - 0.2
    panel = cyl(BASE_R, -0.01, NOTCH_TOP - 0.3) ^ box(-half, half, PANEL_Y, BASE_R + 1, -1, BASE_H)
    panel -= box(-USB_W / 2, USB_W / 2, PANEL_Y - 1, BASE_R + 1, 0.3, 0.3 + USB_H)
    panel -= box(-SD_W / 2, SD_W / 2, PANEL_Y - 1, BASE_R + 1, SHELF_TOP + 0.3, SHELF_TOP + 0.3 + SD_H)
    # Scoop round the SD card so its end can be reached with a fingertip.
    panel -= box(-SD_W / 2 - 2, SD_W / 2 + 2, PANEL_Y + 1.5, BASE_R + 1, SHELF_TOP - 0.7, SHELF_TOP + SD_H + 1.3)
    part += panel

    # Speaker: collar on the plate, grille through it, feet underneath.
    part += cyl(SPEAKER_D / 2 + 1.9, -0.01, 3.0, 0, SPEAKER_Y) - cyl(
        SPEAKER_D / 2 + 0.3, -1, 4, 0, SPEAKER_Y
    )
    spacing = 5.0
    for row in range(-4, 5):
        for col in range(-4, 5):
            x = (col + 0.5 * (row % 2)) * spacing
            y = row * spacing * 0.866
            if (x * x + y * y) ** 0.5 <= SPEAKER_D / 2 - 4.5:
                part -= cyl(1.4, -COVER_T - 1, 1, x, SPEAKER_Y + y)
    for i in range(4):
        angle = np.radians(45 + 90 * i)
        part += cyl(
            4.5, -COVER_T - FOOT_H, -COVER_T + 0.01,
            (BASE_R - 7) * np.cos(angle), (BASE_R - 7) * np.sin(angle),
        )
    return part


# --------------------------------------------------------------------------
# Assembly placement and stand-ins for the electronics (for fit checks)
# --------------------------------------------------------------------------


def place_base_part(part):
    """Stand a flat-modelled base part upright under the torso."""
    return remap(part, (1, 0, 0), (0, 0, -1), (0, 1, 0), (0, -(BASE_H + PED_H), MID_Z))


def place_arm(part, side, angle):
    """side: +1 right, -1 left. angle: 0 hangs down, 90 forward, 180 straight up."""
    a = np.radians(angle)
    along = (0, -np.cos(a), np.sin(a))  # direction the arm points
    across = (0, side * np.sin(a), side * np.cos(a))
    return remap(part, across, along, (side, 0, 0), (side * ARM_X, SHAFT_Y, MID_Z))


def servo_shape():
    """Servo with the top of its tabs at z = 0, shaft pointing up (+z)."""
    half_l, half_w = SERVO_L / 2, SERVO_W / 2
    s = box(-half_l, half_l, -half_w, half_w, -SERVO_TAB_TO_BOTTOM, 4.3)
    s += box(-SERVO_TAB_L / 2, SERVO_TAB_L / 2, -half_w, half_w, -2.5, 0)
    s += cyl(5.9, 4.3, 9.0, -SERVO_SHAFT_OFFSET, 0)  # gear turret
    s += cyl(3.0, 4.3, 7.0, -SERVO_SHAFT_OFFSET + 6.5, 0)  # second gear bump
    s += cyl(2.4, 9.0, SERVO_TAB_TO_TIP, -SERVO_SHAFT_OFFSET, 0)  # shaft
    return s


def servo_mock(side):
    """Shoulder servo. Its tabs sit on the outside of the wall, shaft end up,
    shaft pointing outwards."""
    s = remap(servo_shape(), (0, -1, 0), (0, 0, -1), (1, 0, 0), (TORSO_W / 2 + 2.5, SERVO_Y, MID_Z))
    return s if side > 0 else s.mirror([1, 0, 0])


def spin_servo_mock():
    """Spin servo in the raised arm's frame, shaft up (on the +x side)."""
    return remap(servo_shape(), (0, 0, -1), (-1, 0, 0), (0, 1, 0), (SPIN_X, SPIN_TAB_Y, MID_Z))


def place_scarf_ring(part, angle):
    """Put the flat-modelled ring on the spin servo (on the +x side)."""
    return remap(part.rotate([0, 0, angle]), (1, 0, 0), (0, 0, -1), (0, 1, 0), (SPIN_X, SPIN_HUB_Y, SPIN_Z))


def ring_mock(ring_od, ring_id, leds):
    """LED ring lying flat: board from z = -1.6 to 0, LEDs on top."""
    board = cyl(ring_od / 2, -1.6, 0) - cyl(ring_id / 2, -3, 1)
    led_mid = (ring_od + ring_id) / 4
    h = LED_SIZE / 2
    out = board
    for i in range(leds):
        led = box(-h, h, -h, h, 0, 1.6).translate([led_mid, 0, 0])
        out += led.rotate([0, 0, i * 360 / leds])
    return out


def eye_mock(side, wires=True):
    """Display module: glass, board, tab, and the plugged-in wires behind it."""
    front = DEPTH - FACE  # the board lies against the inside of the face
    part = cyl(DISPLAY_GLASS_D / 2, front - 0.01, front + DISPLAY_GLASS_T)
    part += cyl(DISPLAY_BOARD_D / 2, DISPLAY_BACK_Z, front)
    tab_y1 = -DISPLAY_BOARD_D / 2 + 6
    tab_y0 = -DISPLAY_BOARD_D / 2 - DISPLAY_TAB_LEN
    part += box(-DISPLAY_TAB_W / 2, DISPLAY_TAB_W / 2, tab_y0, tab_y1, DISPLAY_BACK_Z, front)
    part += cyl(DISPLAY_BOARD_D / 2 - 6, DISPLAY_BACK_Z - DISPLAY_BACK, DISPLAY_BACK_Z + 0.01)
    for hole in (-1, 1):  # mounting holes; their front is clear for the peg's pad
        x, y = hole * DISPLAY_HOLE_SPACING / 2, DISPLAY_HOLE_Y - EYE_Y
        part -= cyl(1.1, DISPLAY_BACK_Z - 2, front + 1, x, y)
    # On the front of the tab: the folded ribbon cable and the header's solder joints.
    glass_r = DISPLAY_GLASS_D / 2
    part += box(-8, 8, -glass_r - 4, -glass_r + 3, front - 0.01, front + DISPLAY_GLASS_T - 0.1)
    part += box(-9.5, 9.5, tab_y0 + 1, tab_y0 + 4, front - 0.01, front + 1.0)
    for hole in (-1, 1):
        x, y = hole * DISPLAY_HOLE_SPACING / 2, DISPLAY_HOLE_Y - EYE_Y
        part -= cyl(2.1, front - 0.5, front + 3, x, y)
    if wires:
        part += box(-9.5, 9.5, tab_y0 + 1, tab_y0 + 4, DISPLAY_BACK_Z - DISPLAY_PLUG_DEPTH, DISPLAY_BACK_Z)
    return part.translate([side * EYE_DX, EYE_Y, 0])


def base_ring_mock():
    """The big ring in its channel: board and solder points 2.4 mm, LEDs on top."""
    ring = ring_mock(BASE_RING_OD, BASE_RING_ID, BASE_RING_LEDS).translate([0, 0, 1.6])
    ring += cyl(BASE_RING_OD / 2, -0.8, 0.01) - cyl(BASE_RING_ID / 2, -1, 1)  # solder points
    floor = BASE_H - RING_COVER_T - 0.1 - RING_COVER_GAP - BASE_RING_T
    return place_base_part(ring.translate([0, 0, floor + 0.8]))


def place_ball(part):
    return place_base_part(part.translate([0, -BALL_POS, BASE_H - BALL_SEAT_DEPTH]))


def place_ring_cover(part):
    return place_base_part(part.translate([0, 0, BASE_H - RING_COVER_T]))


def board_mock():
    """ESP32-C3 SuperMini on the base plate, USB end against the back panel."""
    return place_base_part(box(-ESP_W / 2, ESP_W / 2, PANEL_Y - ESP_L, PANEL_Y, 0.5, 0.5 + ESP_H))


def player_mock():
    """MP3 player on the shelf, SD card sticking out through the back panel."""
    part = box(-PLAYER_W / 2, PLAYER_W / 2, PANEL_Y - PLAYER_L, PANEL_Y, SHELF_TOP, SHELF_TOP + PLAYER_H)
    part += box(-5.5, 5.5, PANEL_Y - 0.01, PANEL_Y + 4.0, SHELF_TOP + 1.0, SHELF_TOP + 2.2)  # SD card
    return place_base_part(part)


def speaker_mock():
    return place_base_part(cyl(SPEAKER_D / 2, 0.01, SPEAKER_DEPTH, 0, SPEAKER_Y))


# --------------------------------------------------------------------------
# Output
# --------------------------------------------------------------------------


def to_trimesh(m):
    mesh = m.to_mesh()
    return trimesh.Trimesh(
        vertices=np.asarray(mesh.vert_properties)[:, :3],
        faces=np.asarray(mesh.tri_verts),
        process=False,
    )


def render(parts, path, azimuth, elevation, size=900):
    """Tiny z-buffer renderer: parts is a list of (Manifold, rgb colour)."""
    np.seterr(all="ignore")  # numpy on Apple silicon warns spuriously in matmul
    az, el = np.radians(azimuth), np.radians(elevation)
    rot_y = np.array([[np.cos(az), 0, np.sin(az)], [0, 1, 0], [-np.sin(az), 0, np.cos(az)]])
    rot_x = np.array([[1, 0, 0], [0, np.cos(el), -np.sin(el)], [0, np.sin(el), np.cos(el)]])
    rot = rot_x @ rot_y
    meshes = [(to_trimesh(m), np.array(c, dtype=float)) for m, c in parts]
    all_v = np.vstack([t.vertices @ rot.T for t, _ in meshes])
    lo, hi = all_v.min(0), all_v.max(0)
    scale = (size - 40) / max(hi[0] - lo[0], hi[1] - lo[1])
    image = np.full((size, size, 3), 255, dtype=np.uint8)
    zbuf = np.full((size, size), -np.inf)
    light = np.array([0.35, 0.5, 0.8])
    light /= np.linalg.norm(light)
    for t, colour in meshes:
        v = t.vertices @ rot.T
        px = (v[:, 0] - (lo[0] + hi[0]) / 2) * scale + size / 2
        py = size / 2 - (v[:, 1] - (lo[1] + hi[1]) / 2) * scale
        tri = v[t.faces]
        normals = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
        lengths = np.linalg.norm(normals, axis=1)
        for f, face in enumerate(t.faces):
            if lengths[f] == 0 or normals[f, 2] <= 0:
                continue  # degenerate or facing away
            xs, ys, zs = px[face], py[face], v[face, 2]
            x0, x1 = int(max(xs.min(), 0)), int(min(xs.max() + 1, size - 1))
            y0, y1 = int(max(ys.min(), 0)), int(min(ys.max() + 1, size - 1))
            if x1 < x0 or y1 < y0:
                continue
            gx, gy = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1))
            det = (ys[1] - ys[2]) * (xs[0] - xs[2]) + (xs[2] - xs[1]) * (ys[0] - ys[2])
            if abs(det) < 1e-12:
                continue
            a = ((ys[1] - ys[2]) * (gx - xs[2]) + (xs[2] - xs[1]) * (gy - ys[2])) / det
            b = ((ys[2] - ys[0]) * (gx - xs[2]) + (xs[0] - xs[2]) * (gy - ys[2])) / det
            c = 1 - a - b
            depth = a * zs[0] + b * zs[1] + c * zs[2]
            region = zbuf[y0 : y1 + 1, x0 : x1 + 1]
            mask = (a >= -1e-6) & (b >= -1e-6) & (c >= -1e-6) & (depth > region)
            if not mask.any():
                continue
            shade = 0.35 + 0.65 * max(normals[f] @ light / lengths[f], 0)
            region[mask] = depth[mask]
            image[y0 : y1 + 1, x0 : x1 + 1][mask] = np.clip(colour * shade, 0, 255)
    from matplotlib import image as mpimg

    mpimg.imsave(path, image)


def lay_out(items, gap=4.0, along=0):
    """Puts parts side by side along x (along=0) or y (along=1), centred on
    the other axis and resting on z = 0."""
    out, pos = Manifold(), 0.0
    for item in items:
        lo, hi = item.bounding_box()[:3], item.bounding_box()[3:]
        shift = [0.0, 0.0, -lo[2]]
        shift[along] = pos - lo[along]
        shift[1 - along] = -(lo[1 - along] + hi[1 - along]) / 2
        out += item.translate(shift)
        pos += hi[along] - lo[along] + gap
    return out


def small_parts_plate():
    """Print layout: ring cover, both arms and the ball, already tilted for
    resin printing (slice with no extra tilt). The arms stand on one long
    edge so both faces stay free of support marks; the ball is tilted because
    a flat underside prints badly."""
    arms = lay_out([arm().rotate([0, 75, 0]), arm().rotate([0, 75, 0])])
    column = lay_out([arms, ball().rotate([25, 0, 0])], along=1)
    return lay_out([ring_cover().rotate([0, 75, 0]), column])


def base_plate_and_small_parts():
    """Print layout: the base plate with the small parts next to it."""
    return lay_out([base_plate().rotate([30, 0, 90]), small_parts_plate()])


def main():
    os.makedirs(OUT, exist_ok=True)
    parts = {
        "body": body(),
        "head_fit_test": head_fit_test(),
        "servo_fit_test": servo_fit_test(),
        "servo_fit_pair": servo_fit_pair(),
        "back_cover": back_cover(),
        "arm": arm(),
        "base": base(),
        "base_plate": base_plate(),
        "ring_cover": ring_cover(),
        "ball": ball(),
        "small_parts": small_parts_plate(),
        "plate_and_small_parts": base_plate_and_small_parts(),
        "flag": flag(),
        "spinner_arm": spinner_arm().mirror([1, 0, 0]),
        "scarf_spiral": scarf_spiral(),
    }

    print("Parts")
    for name, part in parts.items():
        mesh = to_trimesh(part)
        mesh.export(os.path.join(OUT, f"{name}.stl"))
        size = mesh.bounds[1] - mesh.bounds[0]
        print(
            f"  {name:13s} {size[0]:5.1f} x {size[1]:5.1f} x {size[2]:5.1f} mm"
            f"  {part.volume() / 1000:5.1f} ml  watertight={mesh.is_watertight}"
            f"  pieces={len(part.decompose())}"
        )

    # Fit checks: nothing may collide, in any arm position.
    placed_base = place_base_part(parts["base"])
    placed_plate = place_base_part(parts["base_plate"])
    placed_cover_ring = place_ring_cover(parts["ring_cover"])
    placed_ball = place_ball(parts["ball"])
    servos = servo_mock(1) + servo_mock(-1)
    eyes = eye_mock(1) + eye_mock(-1)
    inside_base = board_mock() + player_mock() + speaker_mock()
    checks = [
        ("servos vs body", servos, parts["body"]),
        ("servos vs cover", servos, parts["back_cover"]),
        ("servos vs base", servos, placed_base),
        ("servo vs servo", servo_mock(1), servo_mock(-1)),
        ("displays vs body", eyes, parts["body"]),
        ("displays vs cover", eyes, parts["back_cover"]),
        ("display vs display", eye_mock(1), eye_mock(-1)),
        ("LED ring vs base", base_ring_mock(), placed_base),
        ("LED ring vs cover", base_ring_mock(), placed_cover_ring),
        ("ring cover vs base", placed_cover_ring, placed_base),
        ("ESP32 vs base", board_mock(), placed_base),
        ("ESP32 vs plate", board_mock(), placed_plate),
        ("player vs base", player_mock(), placed_base),
        ("player vs plate", player_mock(), placed_plate),
        ("speaker vs base", speaker_mock(), placed_base),
        ("speaker vs plate", speaker_mock(), placed_plate),
        ("boards vs speaker", board_mock() + player_mock(), speaker_mock()),
        ("ESP32 vs player", board_mock(), player_mock()),
        ("base vs body", placed_base, parts["body"]),
        ("base vs cover", placed_base, parts["back_cover"]),
        ("plate vs base", placed_plate, placed_base),
        ("cover vs body", parts["back_cover"], parts["body"]),
        ("ball vs base", placed_ball, placed_base),
        ("ball vs body", placed_ball, parts["body"]),
        ("ball vs ring cover", placed_ball, placed_cover_ring),
    ]
    print("Collisions (should all be 0)")
    for label, a, b in checks:
        print(f"  {label:18s} {(a ^ b).volume():8.2f} mm3")
    fixed = (
        parts["body"] + parts["back_cover"] + placed_base + placed_plate + servos
        + placed_cover_ring + placed_ball
    )
    worst = 0.0
    for side in (-1, 1):
        for angle in range(0, 181, 5):
            for held in (Manifold(), parts["flag"]):
                swept = place_arm(parts["arm"] + held, side, angle)
                worst = max(worst, (swept ^ fixed).volume())
    print(f"  {'arms, 0-180 deg':18s} {worst:8.2f} mm3")
    print(f"  {'flag vs arm':18s} {(parts['flag'] ^ parts['arm']).volume():8.2f} mm3")

    # Optional spinning scarf: replaces the right arm and its servo.
    spin_servo = spin_servo_mock().mirror([1, 0, 0])
    spin_fixed = (
        parts["body"] + parts["back_cover"] + placed_base + servo_mock(1)
        + parts["spinner_arm"] + spin_servo
    )

    def ring_at(angle):
        return place_scarf_ring(parts["scarf_spiral"], angle).mirror([1, 0, 0])

    spin_checks = [
        (parts["spinner_arm"] ^ (parts["body"] + parts["back_cover"] + spin_servo)).volume()
    ]
    spin_checks += [(ring_at(angle) ^ spin_fixed).volume() for angle in range(0, 360, 15)]
    print(f"  {'optional spinner':18s} {max(spin_checks):8.2f} mm3")

    print(f"Gap between arm and torso side: {ARM_X - TORSO_W / 2:.1f} mm")
    print(f"Gap between raised arm and head: {ARM_X - HEAD_W / 2:.1f} mm")
    print(f"Gap between arm and base: {ARM_X - BASE_R:.1f} mm")
    print(f"Total height: {FOOT_H + COVER_T + BASE_H + PED_H + HEAD_TOP:.0f} mm")

    # Previews in the suggested paint scheme: red kit, white details.
    red, white, dark = (205, 35, 50), (238, 238, 238), (70, 72, 80)
    blue, glow, gold = (70, 110, 200), (250, 225, 150), (200, 160, 60)
    green = (70, 150, 90)
    badge = emblem_layers()
    logo_red, logo_blue = (220, 5, 45), (0, 102, 178)
    body_look = [
        (body_shell(), red), (scarf(), white), (badge["disc"], white),
        (badge["white"], white), (badge["red"], logo_red), (badge["blue"], logo_blue),
    ]
    base_look = [
        (placed_base, dark), (placed_plate, dark), (placed_ball, white),
        (placed_cover_ring, glow),
    ]
    cover_look = [(parts["back_cover"], red)]
    electronics = [(servos, blue), (eyes, (25, 25, 30))]

    def arms(right, left):
        return [
            (place_arm(parts["arm"], 1, right), white),
            (place_arm(parts["arm"], -1, left), white),
        ]

    cheering = body_look + cover_look + base_look + electronics + arms(165, 140)
    render(cheering, os.path.join(OUT, "preview_front.png"), 0, 0)
    render(cheering, os.path.join(OUT, "preview_angle.png"), -30, 20)
    render(cheering, os.path.join(OUT, "preview_back.png"), 160, 15)
    render(cheering, os.path.join(OUT, "preview_front_large.png"), 0, 0, 1800)
    render([(body_shell() ^ box(-TORSO_W / 2, TORSO_W / 2, 2, TORSO_H - 1, DEPTH - 2, DEPTH + 5), red)] + body_look[1:],
           os.path.join(OUT, "preview_badge.png"), 0, 0, 1400)
    resting = body_look + base_look + electronics + arms(0, 0)
    render(resting, os.path.join(OUT, "preview_arms_down.png"), -30, 20)
    inside = [
        (placed_plate, dark), (board_mock(), green), (player_mock(), gold), (speaker_mock(), blue),
    ]
    render(inside, os.path.join(OUT, "preview_base_inside.png"), 150, 35, 700)
    render(inside, os.path.join(OUT, "preview_base_inside_front.png"), -30, 35, 700)
    render([(parts["base"], dark), (base_ring_mock().transform(np.column_stack([(1, 0, 0), (0, 0, 1), (0, -1, 0), (0, MID_Z, BASE_H + PED_H)]).astype(float)), glow)],
           os.path.join(OUT, "preview_base_top.png"), 0, 50, 700)
    head_inside = body_look + [(eye_mock(1), glow), (eye_mock(-1, wires=False), glow)]
    render(head_inside, os.path.join(OUT, "preview_head_inside_angle.png"), 150, 25)


if __name__ == "__main__":
    main()

"""Downloads the club logos the robot shows. They are not kept in this
repository (they belong to the clubs), so run this once after cloning:

    cad/.venv/bin/python tools/fetch_logos.py
    cad/.venv/bin/python tools/make_assets.py

The logos come from football-logos.cc and go to logos/ (for the firmware),
site/public/logos/ (for the control page) and cad/assets/ (for the badge on
the robot's chest). To add a club, add it to CLUBS below and to CLUBS in
site/src/live.js.
"""

import re
import shutil
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SITE = "https://football-logos.cc"

# country page on the site -> the clubs' names there (also our file names)
CLUBS = {
    "germany": [
        "augsburg", "bayer-leverkusen", "bayern-munchen", "borussia-dortmund",
        "borussia-monchengladbach", "eintracht-frankfurt", "freiburg", "hamburger-sv",
        "hertha-bsc", "hoffenheim", "koln", "mainz-05", "paderborn", "rb-leipzig",
        "schalke-04", "sv-elversberg", "union-berlin", "vfb-stuttgart", "werder-bremen",
    ],
    "czech-republic": ["slavia-praha"],
    "england": ["manchester-united"],
    "spain": ["real-betis"],
}


def fetch(url):
    request = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return response.read()


def logo(page, country, club, size):
    """The picture of `club` at `size` pixels; its address is on the country's page."""
    found = re.search(
        rf"assets\.football-logos\.cc/logos/{country}/{size}x{size}/{re.escape(club)}\.[0-9a-f]+\.png",
        page,
    )
    if not found:
        raise SystemExit(f"{club}: not found on {SITE}/{country}/")
    return fetch("https://" + found.group(0))


def main():
    folders = [ROOT / "logos", ROOT / "site" / "public" / "logos", ROOT / "cad" / "assets"]
    for folder in folders:
        folder.mkdir(parents=True, exist_ok=True)
    for country, clubs in CLUBS.items():
        page = fetch(f"{SITE}/{country}/").decode("utf-8", "replace")
        for club in clubs:
            target = folders[0] / f"{club}.png"
            target.write_bytes(logo(page, country, club, 256))
            shutil.copy(target, folders[1] / target.name)
            print(f"{club}.png")
            if club == "bayern-munchen":
                (folders[2] / "bayern-munchen-700.png").write_bytes(logo(page, country, club, 700))
                print("bayern-munchen-700.png (chest badge)")


if __name__ == "__main__":
    main()

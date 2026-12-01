"""Erzeugt latest.json für den Tauri-Updater aus den signierten Release-Artefakten."""
import glob
import json
import os
import sys
from datetime import datetime, timezone

tag, repo, folder, out = sys.argv[1:5]
base = f"https://github.com/{repo}/releases/download/{tag}"

# Plattform -> Glob des Update-Pakets (die zugehörige .sig liegt daneben)
targets = {
    "windows-x86_64": "*-setup.exe",
    "linux-x86_64": "*.AppImage",
    "darwin-aarch64": "*.app.tar.gz",
}

platforms = {}
for key, pattern in targets.items():
    files = [f for f in glob.glob(os.path.join(folder, pattern)) if not f.endswith(".sig")]
    if not files:
        print(f"Warnung: kein Artefakt für {key}", file=sys.stderr)
        continue
    f = files[0]
    with open(f + ".sig", encoding="utf-8") as sig:
        platforms[key] = {"signature": sig.read().strip(), "url": f"{base}/{os.path.basename(f)}"}

if not platforms:
    sys.exit("Keine Update-Artefakte gefunden")

with open(out, "w", encoding="utf-8") as fh:
    json.dump(
        {
            "version": tag.lstrip("v"),
            "notes": f"SpectraSync {tag}",
            "pub_date": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "platforms": platforms,
        },
        fh,
        indent=2,
    )

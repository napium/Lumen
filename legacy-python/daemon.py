"""RGB-Daemon: startet den Audio-Effekt automatisch, wenn Spotify Ton ausgibt, sonst läuft der Ruhe-Effekt.

  python daemon.py            (als Administrator; Strg+C beendet und schaltet alles aus)

Einstellungen in rgb_config.json (wird laufend neu gelesen, also live änderbar - später per Rust-Oberfläche):
  idle_effect     Effekt ohne Musik: off | static | rainbow | breathe | comet | fire | aurora | cpu | gpu | ram | temp | system
  idle_color      RRGGBB (für static/breathe/comet), optional
  idle_speed      Geschwindigkeit des Ruhe-Effekts
  brightness      0-255
  auto_audio      true/false: Audio-Effekt bei Musik automatisch starten
  player          Prozessname, z. B. Spotify.exe
  stop_delay      Sekunden Stille, bis zurück zum Ruhe-Effekt
"""
import json
import os
import signal
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
CONFIG = os.path.join(HERE, "rgb_config.json")
DEFAULTS = {
    "idle_effect": "system", "idle_color": "", "idle_speed": 0.3, "brightness": 200,
    "auto_audio": True, "player": "Spotify.exe", "stop_delay": 8,
}


def load_config():
    cfg = dict(DEFAULTS)
    try:
        with open(CONFIG, encoding="utf-8") as f:
            cfg.update(json.load(f))
    except FileNotFoundError:
        with open(CONFIG, "w", encoding="utf-8") as f:
            json.dump(DEFAULTS, f, indent=2)
    except (json.JSONDecodeError, OSError):
        pass
    return cfg


def player_active(name):
    from pycaw.pycaw import AudioUtilities, IAudioMeterInformation
    for s in AudioUtilities.GetAllSessions():
        if s.Process and s.Process.name().lower() == name.lower():
            if s._ctl.QueryInterface(IAudioMeterInformation).GetPeakValue() > 0.001:
                return True
    return False


def rgb(*args):
    return [sys.executable, "-u", os.path.join(HERE, "rgb.py"), *args]


def command(cfg, music):
    br = ["--brightness", str(cfg["brightness"])]
    if music:
        return rgb("effect", "audio", *br)
    if cfg["idle_effect"] == "off":
        return None
    cmd = rgb("effect", cfg["idle_effect"], "--speed", str(cfg["idle_speed"]), *br)
    if cfg["idle_color"]:
        cmd += ["--color", cfg["idle_color"]]
    return cmd


def main():
    if hasattr(signal, "SIGBREAK"):
        signal.signal(signal.SIGBREAK, signal.default_int_handler)
    child, current, music, last_sound = None, "unset", False, 0.0
    try:
        while True:
            cfg = load_config()
            now = time.time()
            try:
                if cfg["auto_audio"] and player_active(cfg["player"]):
                    last_sound = now
            except Exception as e:
                print(f"[-] Audio-Erkennung: {e}")
            music = cfg["auto_audio"] and now - last_sound < cfg["stop_delay"]
            cmd = command(cfg, music)
            if cmd != current or (child and child.poll() is not None):
                if child and child.poll() is None:
                    child.terminate()
                    child.wait()
                if cmd is None:
                    subprocess.run(rgb("off"), stdout=subprocess.DEVNULL, check=False)
                child = subprocess.Popen(cmd) if cmd else None
                current = cmd
                print("->", "Audio" if music else cfg["idle_effect"], flush=True)
            time.sleep(0.5)
    except KeyboardInterrupt:
        pass
    finally:
        if child and child.poll() is None:
            child.terminate()
            child.wait()
        subprocess.run(rgb("off"), stdout=subprocess.DEVNULL, check=False)


if __name__ == "__main__":
    main()

"""Hintergrund-Sampler für systemreaktive Effekte: CPU, RAM, GPU, Netzwerk, Festplatte, Audio-Spektrum.

Alle Werte sind auf 0..1 normiert (liquid in °C). Es werden nur die Quellen gestartet, die ein Effekt braucht.
"""
import subprocess
import threading
import time

import numpy as np
import psutil

BANDS = 16
GPU_CMD = (
    "Get-Counter '\\GPU Engine(*)\\Utilization Percentage' -Continuous | "
    "ForEach-Object { ($_.CounterSamples | Measure-Object CookedValue -Sum).Sum }"
)


class Metrics:
    def __init__(self):
        self.cpu = self.ram = self.gpu = 0.0
        self.liquid = 30.0
        self.bands = [0.0] * BANDS
        self._stop = threading.Event()
        self._proc = None

    def start(self, need):
        if "sys" in need:
            self._thread(self._sys_loop)
        if "gpu" in need:
            self._thread(self._gpu_loop)
        if "audio" in need:
            self._thread(self._audio_loop)

    def stop(self):
        self._stop.set()
        if self._proc:
            self._proc.terminate()

    def _thread(self, fn):
        threading.Thread(target=fn, daemon=True).start()

    def _sys_loop(self):
        psutil.cpu_percent(None)
        while not self._stop.wait(0.5):
            self.cpu = psutil.cpu_percent(None) / 100
            self.ram = psutil.virtual_memory().percent / 100

    def _gpu_loop(self):
        self._proc = subprocess.Popen(
            ["powershell", "-NoProfile", "-Command", GPU_CMD],
            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True,
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
        )
        for line in self._proc.stdout:
            try:
                self.gpu = min(1.0, float(line.strip().replace(",", ".")) / 100)
            except ValueError:
                pass

    def _audio_loop(self):
        import soundcard as sc
        rate, frames = 48000, 1024
        edges = np.geomspace(40, 16000, BANDS + 1)
        freqs = np.fft.rfftfreq(frames, 1 / rate)
        idx = [np.where((freqs >= edges[i]) & (freqs < edges[i + 1]))[0] for i in range(BANDS)]
        window = np.hanning(frames)
        peak = np.full(BANDS, 1e-3)
        mic = sc.get_microphone(sc.default_speaker().name, include_loopback=True)
        with mic.recorder(samplerate=rate, channels=2) as rec:
            while not self._stop.is_set():
                mono = rec.record(numframes=frames).mean(axis=1)
                spec = np.abs(np.fft.rfft(mono * window))
                raw = np.array([np.log1p(spec[i].mean() * 50) if len(i) else 0 for i in idx])
                peak = np.maximum(peak * 0.995, np.maximum(raw, 0.3))
                new = np.clip(raw / peak, 0, 1) ** 3
                old = np.array(self.bands)
                # schneller Anstieg, langsamer Abfall
                self.bands = [float(v) for v in np.where(new > old, new, old * 0.85 + new * 0.15)]

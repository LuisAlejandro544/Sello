import math
import struct
import wave

SR = 44100
DUR = 18.0
N = int(SR * DUR)

buf_l = [0.0] * N
buf_r = [0.0] * N

def add_impact(t0, freq_start=150.0, freq_end=38.0, dur=0.42, vol=0.55):
    i0 = int(t0 * SR)
    length = int(dur * SR)
    phase = 0.0
    for k in range(length):
        idx = i0 + k
        if idx >= N:
            break
        u = k / length
        freq = freq_start * ((freq_end / freq_start) ** (u ** 0.55))
        phase += 2.0 * math.pi * freq / SR
        env = (1.0 - u) ** 2.1
        s = math.tanh(math.sin(phase) * 1.9) * env * vol
        buf_l[idx] += s
        buf_r[idx] += s

def add_whoosh(t0, dur=0.22, vol=0.16, pan=0.0):
    i0 = int(t0 * SR)
    length = int(dur * SR)
    seed = 1337
    prev = 0.0
    for k in range(length):
        idx = i0 + k
        if idx >= N:
            break
        seed = (1103515245 * seed + 12345) & 0x7FFFFFFF
        n = (seed / 0x7FFFFFFF) * 2.0 - 1.0
        u = k / length
        alpha = 0.08 + 0.35 * math.sin(math.pi * u)
        prev = prev + alpha * (n - prev)
        env = math.sin(math.pi * u) ** 1.4
        s = prev * env * vol
        buf_l[idx] += s * (1.0 - max(0.0, pan))
        buf_r[idx] += s * (1.0 + min(0.0, pan))

def add_pop(t0, freq=520.0, dur=0.09, vol=0.16, pan=0.0):
    i0 = int(t0 * SR)
    length = int(dur * SR)
    phase = 0.0
    for k in range(length):
        idx = i0 + k
        if idx >= N:
            break
        u = k / length
        f = freq * (1.0 + 0.55 * u)
        phase += 2.0 * math.pi * f / SR
        env = (1.0 - u) ** 3.2
        s = math.sin(phase) * env * vol
        buf_l[idx] += s * (1.0 - max(0.0, pan))
        buf_r[idx] += s * (1.0 + min(0.0, pan))

def add_slash(t0, dur=0.16, vol=0.28):
    i0 = int(t0 * SR)
    length = int(dur * SR)
    phase = 0.0
    seed = 424242
    for k in range(length):
        idx = i0 + k
        if idx >= N:
            break
        u = k / length
        f = 1800.0 * ((220.0 / 1800.0) ** u)
        phase += 2.0 * math.pi * f / SR
        seed = (1664525 * seed + 1013904223) & 0xFFFFFFFF
        noise = (seed / 0xFFFFFFFF) * 2.0 - 1.0
        env = (1.0 - u) ** 1.8
        s = (0.55 * math.sin(phase) + 0.45 * noise) * env * vol
        buf_l[idx] += s
        buf_r[idx] += s

def add_tick(t0, vol=0.06, accent=False):
    i0 = int(t0 * SR)
    length = int(0.045 * SR)
    f = 980.0 if accent else 620.0
    for k in range(length):
        idx = i0 + k
        if idx >= N:
            break
        u = k / length
        env = (1.0 - u) ** 4.0
        s = math.sin(2.0 * math.pi * f * (k / SR)) * env * vol
        buf_l[idx] += s
        buf_r[idx] += s

# Pulso rítmico sutil (125 BPM -> cada 0.48s)
beat = 0.48
t = 0.0
bi = 0
while t < DUR - 0.1:
    if bi % 4 == 0:
        add_impact(t, freq_start=92.0, freq_end=38.0, dur=0.18, vol=0.16)
    add_tick(t, vol=0.045 if bi % 2 == 0 else 0.025, accent=(bi % 4 == 0))
    t += beat
    bi += 1

# Escena 1: Hook (0.0s - 3.4s)
add_impact(0.02, 160.0, 34.0, 0.48, 0.58)
add_slash(0.72, 0.18, 0.34)
add_pop(1.35, 420.0, 0.10, 0.18)
add_whoosh(3.22, 0.24, 0.22, 0.25)

# Escena 2: Por qué no memes (3.4s - 7.8s)
add_impact(3.40, 125.0, 42.0, 0.32, 0.42)
add_slash(4.45, 0.16, 0.30)
add_pop(5.30, 380.0, 0.10, 0.16)
add_pop(6.25, 500.0, 0.09, 0.12)
add_whoosh(7.62, 0.24, 0.22, -0.25)

# Escena 3: 8 imágenes limpias del CLI (7.8s - 13.2s)
add_impact(7.80, 140.0, 40.0, 0.34, 0.44)
for idx in range(8):
    tt = 8.18 + idx * 0.28
    pan = -0.35 if idx % 2 == 0 else 0.35
    add_pop(tt, 420.0 + idx * 45.0, 0.085, 0.16, pan)
add_whoosh(13.02, 0.24, 0.24, 0.3)

# Escena 4: Teaser de logro (13.2s - 18.0s)
add_impact(13.20, 165.0, 36.0, 0.45, 0.52)
add_pop(13.75, 360.0, 0.09, 0.15)
add_pop(14.15, 480.0, 0.09, 0.16)
add_pop(14.55, 620.0, 0.10, 0.18)
add_impact(15.20, 190.0, 36.0, 0.42, 0.56)
add_pop(16.10, 740.0, 0.10, 0.15)

with wave.open("/tmp/sello-video/public/cp1_sfx.wav", "w") as wf:
    wf.setnchannels(2)
    wf.setsampwidth(2)
    wf.setframerate(SR)
    frames = bytearray()
    for i in range(N):
        sl = max(-0.95, min(0.95, buf_l[i]))
        sr = max(-0.95, min(0.95, buf_r[i]))
        frames += struct.pack("<hh", int(sl * 32767), int(sr * 32767))
    wf.writeframes(frames)

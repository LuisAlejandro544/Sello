"""Genera voz dinámica en español (edge-tts) leyendo los números REALES de src/data/real_bench.json
+ cama rítmica 124 BPM + SFX de corte y sincroniza timeline.json al frame exacto."""
import asyncio
import json
import math
import os
import struct
import subprocess
import wave
import edge_tts

VOICE = os.getenv("TTS_VOICE", "es-CO-GonzaloNeural")
RATE = os.getenv("TTS_RATE", "+18%")
PITCH = os.getenv("TTS_PITCH", "+3Hz")
FPS = 30
SR = 44100


def fmt_es(num: float, decimals: int = 1) -> str:
    s = f"{num:.{decimals}f}"
    return s.replace(".", " punto ")


def build_scenes(bench: dict) -> list[dict]:
    sm = bench["summary"]
    meme = bench["meme"]
    wins = sm["winsVsWebp"]
    avg_dec = fmt_es(sm["avgDecMs"], 1)
    tot_sello = fmt_es(sm["totalSelloKb"], 0)
    tot_gif = fmt_es(sm["totalGifKb"], 0)
    meme_kb = fmt_es(meme["origKb"], 1)
    best_gif_x = fmt_es(sm["bestVsGif"]["x"], 1)

    return [
        {
            "id": "hook",
            "pauseAfter": 0.20,
            "text": "¿Qué pasa si pruebas tu propio formato en Rust con las ocho imágenes reales de este video? Nada de números reciclados: hoy corremos el benchmark en vivo.",
        },
        {
            "id": "memeFalse",
            "pauseAfter": 0.22,
            "text": f"Esta fue la primera imagen que probamos: un meme de apenas doscientos veintiocho por doscientos veintiuno y {meme_kb} kilobytes en JPEG. Con eso salían resultados falsos.",
        },
        {
            "id": "grid8",
            "pauseAfter": 0.20,
            "text": "Por eso esta vez metimos exactamente estas ocho imágenes limpias en quinientos doce por quinientos doce directo al binario de Sello en Rust.",
        },
        {
            "id": "cliCapture",
            "pauseAfter": 0.24,
            "text": f"Y no lo digo yo, lo dice la CLI. Mira la captura real de la consola corriendo las ocho pruebas: decodifica en promedio en {avg_dec} milisegundos.",
        },
        {
            "id": "allResults",
            "pauseAfter": 0.24,
            "text": f"Aquí están los resultados de todas, no solo una: en total Sello pesó {tot_sello} kilobytes frente a {tot_gif} en GIF, llegando hasta {best_gif_x} veces menos y ganando a WebP en {wins} de ocho.",
        },
        {
            "id": "outro",
            "pauseAfter": 0.42,
            "text": "Aclaración importante: esto aún no está listo para uso público, pero lo seguiremos mejorando. Comenta qué imagen difícil metemos en la próxima prueba.",
        },
    ]


def get_duration(path: str) -> float:
    out = subprocess.check_output(
        [
            "ffprobe", "-v", "error",
            "-show_entries", "format=duration",
            "-of", "default=noprint_wrappers=1:nokey=1",
            path,
        ],
        text=True,
    ).strip()
    return float(out)


async def synth_all(scenes: list[dict], voice_dir: str):
    os.makedirs(voice_dir, exist_ok=True)
    print(f"Usando voz={VOICE} rate={RATE} pitch={PITCH}")
    for sc in scenes:
        mp3 = os.path.join(voice_dir, f"{sc['id']}.mp3")
        for attempt in range(1, 4):
            try:
                comm = edge_tts.Communicate(sc["text"], VOICE, rate=RATE, pitch=PITCH)
                await comm.save(mp3)
                print(f"TTS OK: {mp3}")
                break
            except Exception as err:
                if attempt == 3:
                    raise
                print(f"TTS reintento {attempt}/3 para {sc['id']}: {err}")
                await asyncio.sleep(2.0 * attempt)


def make_sfx_bed(total_dur: float, cut_times: list[float], out_wav: str):
    n = int(SR * total_dur)
    l = [0.0] * n
    r = [0.0] * n

    def add_impact(t0, f0=145.0, f1=40.0, dur=0.30, vol=0.22):
        i0 = int(t0 * SR)
        ln = int(dur * SR)
        ph = 0.0
        for k in range(ln):
            idx = i0 + k
            if idx >= n:
                break
            u = k / ln
            f = f0 * ((f1 / f0) ** (u ** 0.55))
            ph += 2.0 * math.pi * f / SR
            s = math.tanh(math.sin(ph) * 1.65) * ((1.0 - u) ** 2.3) * vol
            l[idx] += s
            r[idx] += s

    def add_whoosh(t0, dur=0.22, vol=0.12):
        i0 = int(t0 * SR)
        ln = int(dur * SR)
        seed = 2026
        prev = 0.0
        for k in range(ln):
            idx = i0 + k
            if idx >= n:
                break
            seed = (1103515245 * seed + 12345) & 0x7FFFFFFF
            noise = (seed / 0x7FFFFFFF) * 2.0 - 1.0
            u = k / ln
            alpha = 0.10 + 0.34 * math.sin(math.pi * u)
            prev += alpha * (noise - prev)
            s = prev * (math.sin(math.pi * u) ** 1.3) * vol
            l[idx] += s
            r[idx] += s

    def add_hat(t0, vol=0.016, open_hat=False):
        i0 = int(t0 * SR)
        ln = int((0.055 if open_hat else 0.025) * SR)
        seed = 777 + int(t0 * 100)
        for k in range(ln):
            idx = i0 + k
            if idx >= n:
                break
            seed = (1103515245 * seed + 12345) & 0x7FFFFFFF
            noise = (seed / 0x7FFFFFFF) * 2.0 - 1.0
            u = k / ln
            s = noise * ((1.0 - u) ** 3.8) * vol
            l[idx] += s * (0.85 if open_hat else 1.0)
            r[idx] += s

    def add_synth_blip(t0, freq, dur=0.13, vol=0.024):
        i0 = int(t0 * SR)
        ln = int(dur * SR)
        for k in range(ln):
            idx = i0 + k
            if idx >= n:
                break
            u = k / ln
            env = math.sin(math.pi * min(1.0, u * 6.0)) * ((1.0 - u) ** 2.6)
            s = (math.sin(2.0 * math.pi * freq * (k / SR)) + 0.22 * math.sin(4.0 * math.pi * freq * (k / SR))) * env * vol
            l[idx] += s
            r[idx] += s

    beat = 60.0 / 124.0
    notes = [220.0, 261.63, 293.66, 329.63, 261.63, 329.63, 392.0, 329.63]
    t = 0.0
    bi = 0
    while t < total_dur - 0.1:
        if bi % 2 == 0:
            add_impact(t, 92.0, 38.0, 0.16, 0.068 if bi % 4 == 0 else 0.045)
        if bi % 2 == 1:
            add_hat(t, 0.015, open_hat=(bi % 4 == 3))
        add_hat(t + beat * 0.5, 0.008)
        if bi % 2 == 0:
            add_synth_blip(t, notes[(bi // 2) % len(notes)], 0.14, 0.022)
        t += beat
        bi += 1

    add_impact(0.02, 165.0, 34.0, 0.36, 0.24)
    for ct in cut_times:
        add_whoosh(max(0.0, ct - 0.19), 0.22, 0.12)
        add_impact(ct, 138.0, 42.0, 0.24, 0.18)

    with wave.open(out_wav, "w") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(SR)
        buf = bytearray()
        for i in range(n):
            sl = max(-0.92, min(0.92, l[i]))
            sr = max(-0.92, min(0.92, r[i]))
            buf += struct.pack("<hh", int(sl * 32767), int(sr * 32767))
        wf.writeframes(buf)


def main():
    with open("src/data/real_bench.json", "r", encoding="utf-8") as f:
        bench = json.load(f)
    scenes = build_scenes(bench)
    voice_dir = "public/voice"
    asyncio.run(synth_all(scenes, voice_dir))

    timeline_scenes = {}
    cut_times = []
    inputs = []
    filter_parts = []
    cur_sec = 0.12

    for idx, sc in enumerate(scenes):
        mp3 = os.path.join(voice_dir, f"{sc['id']}.mp3")
        dur = get_duration(mp3)
        start_sec = cur_sec
        scene_dur = dur + sc["pauseAfter"]
        end_sec = start_sec + scene_dur
        timeline_scenes[sc["id"]] = {
            "startFrame": int(round((0.0 if idx == 0 else start_sec) * FPS)),
            "endFrame": int(round(end_sec * FPS)),
            "voiceStartSec": round(start_sec, 3),
            "voiceDurSec": round(dur, 3),
        }
        if idx > 0:
            cut_times.append(start_sec)
        delay_ms = int(round(start_sec * 1000))
        inputs.extend(["-i", mp3])
        filter_parts.append(f"[{idx}:a]adelay={delay_ms}:all=1,volume=1.22[a{idx}]")
        cur_sec = end_sec

    total_dur = cur_sec
    total_frames = int(math.ceil(total_dur * FPS))
    timeline_scenes[scenes[-1]["id"]]["endFrame"] = total_frames

    prev_end = 0
    for sc in scenes:
        info = timeline_scenes[sc["id"]]
        info["startFrame"] = prev_end
        info["durationFrames"] = max(30, info["endFrame"] - prev_end)
        prev_end = info["endFrame"]

    sfx_wav = "public/voice/sfx_bed.wav"
    make_sfx_bed(total_dur, cut_times, sfx_wav)

    bed_idx = len(scenes)
    inputs.extend(["-i", sfx_wav])
    filter_parts.append(f"[{bed_idx}:a]volume=0.80[bed]")
    mix_labels = "".join(f"[a{i}]" for i in range(len(scenes))) + "[bed]"
    filter_parts.append(
        f"{mix_labels}amix=inputs={len(scenes)+1}:duration=longest:dropout_transition=0:normalize=0,alimiter=limit=0.95[out]"
    )

    out_master = "public/voice_master.wav"
    cmd = [
        "ffmpeg", "-y", "-v", "error",
        *inputs,
        "-filter_complex", ";".join(filter_parts),
        "-map", "[out]",
        "-ar", str(SR), "-ac", "2",
        "-t", f"{total_dur:.3f}",
        out_master,
    ]
    subprocess.run(cmd, check=True)

    tl = {
        "fps": FPS,
        "totalFrames": total_frames,
        "totalSeconds": round(total_dur, 2),
        "voice": VOICE,
        "rate": RATE,
        "pitch": PITCH,
        "scenes": timeline_scenes,
    }
    with open("src/data/timeline.json", "w", encoding="utf-8") as f:
        json.dump(tl, f, indent=2)
    print("TIMELINE OK:", json.dumps(tl, indent=2))


if __name__ == "__main__":
    main()

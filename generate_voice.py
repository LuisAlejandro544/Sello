"""
Genera la narración en español con `edge-tts` (es-MX-JorgeNeural), mide la duración
exacta de cada escena con `ffprobe`, mezcla un pulso rítmico sutil + SFX sin tapar la voz,
y escribe `src/data/timeline.json` para que Remotion sincronice cada corte y subtítulo al frame.
"""
import asyncio
import json
import math
import os
import struct
import subprocess
import wave

import edge_tts

VOICE = "es-MX-JorgeNeural"
RATE = "+4%"
FPS = 30
SR = 44100

SCENES = [
    {
        "id": "hook",
        "pauseAfter": 0.45,
        "text": "Deja de usar GIF. Mira lo que logra Sello v1, mi formato propio de stickers hecho en Rust. En pruebas de consola CLI, aplasta al GIF hasta ocho punto ocho veces en tamaño.",
    },
    {
        "id": "noMemes",
        "pauseAfter": 0.45,
        "text": "Primero, una aclaración honesta. En los benchmarks del CLI no usamos memes de internet. Casi todos ya vienen recomprimidos en JPEG y en baja resolución. Medir un códec con una imagen destruida da datos falsos.",
    },
    {
        "id": "grid8",
        "pauseAfter": 0.45,
        "text": "Así que probamos ocho imágenes limpias en quinientos doce por quinientos doce: gato, café, gráficos planos, recorte con transparencia y cuatro fotos reales de alta resolución de Wikimedia Commons.",
    },
    {
        "id": "zoomShowcase",
        "pauseAfter": 0.45,
        "text": "Mira el nivel de detalle: un retrato cercano con pecas y cabello, macro de gotas en musgo, una guacamaya con plumas ultra saturadas y Times Square lleno de neón y texto diminuto.",
    },
    {
        "id": "bars",
        "pauseAfter": 0.45,
        "text": "En el retrato a calidad cuarenta y cinco, Sello v1 pesó nueve punto noventa y cinco kilobytes. Menos que JPEG y diecisiete punto cinco por ciento menos que WebP, decodificando en unos doce milisegundos con matemática entera.",
    },
    {
        "id": "outro",
        "pauseAfter": 0.60,
        "text": "Pero no todo es perfecto. Sello v1 todavía pierde contra AV1 y, en escenas extremas como neón y plumas, queda un poco atrás de WebP. En la Parte dos te muestro cómo vamos a mejorarlo.",
    },
]


def get_duration(path: str) -> float:
    out = subprocess.check_output(
        [
            "ffprobe",
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            path,
        ],
        text=True,
    ).strip()
    return float(out)


async def synth_all(voice_dir: str):
    os.makedirs(voice_dir, exist_ok=True)
    for sc in SCENES:
        mp3 = os.path.join(voice_dir, f"{sc['id']}.mp3")
        for attempt in range(1, 4):
            try:
                comm = edge_tts.Communicate(sc["text"], VOICE, rate=RATE)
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

    def add_impact(t0, f0=135.0, f1=38.0, dur=0.36, vol=0.22):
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
            s = math.tanh(math.sin(ph) * 1.6) * ((1.0 - u) ** 2.2) * vol
            l[idx] += s
            r[idx] += s

    def add_whoosh(t0, dur=0.24, vol=0.10):
        i0 = int(t0 * SR)
        ln = int(dur * SR)
        seed = 1337
        prev = 0.0
        for k in range(ln):
            idx = i0 + k
            if idx >= n:
                break
            seed = (1103515245 * seed + 12345) & 0x7FFFFFFF
            noise = (seed / 0x7FFFFFFF) * 2.0 - 1.0
            u = k / ln
            alpha = 0.08 + 0.30 * math.sin(math.pi * u)
            prev += alpha * (noise - prev)
            s = prev * (math.sin(math.pi * u) ** 1.4) * vol
            l[idx] += s
            r[idx] += s

    def add_tick(t0, vol=0.022, accent=False):
        i0 = int(t0 * SR)
        ln = int(0.04 * SR)
        f = 880.0 if accent else 580.0
        for k in range(ln):
            idx = i0 + k
            if idx >= n:
                break
            u = k / ln
            s = math.sin(2.0 * math.pi * f * (k / SR)) * ((1.0 - u) ** 4.2) * vol
            l[idx] += s
            r[idx] += s

    # Pulso suave de fondo (no compite con la voz)
    t = 0.0
    bi = 0
    while t < total_dur - 0.1:
        if bi % 4 == 0:
            add_impact(t, 82.0, 36.0, 0.18, 0.065)
        add_tick(t, 0.018 if bi % 2 == 0 else 0.010, accent=(bi % 4 == 0))
        t += 0.50
        bi += 1

    # Impacto y whoosh en cada corte de escena
    add_impact(0.02, 155.0, 34.0, 0.42, 0.24)
    for ct in cut_times:
        add_whoosh(max(0.0, ct - 0.20), 0.24, 0.11)
        add_impact(ct, 130.0, 40.0, 0.28, 0.17)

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
    voice_dir = "public/voice"
    asyncio.run(synth_all(voice_dir))

    timeline_scenes = {}
    cut_times = []
    inputs = []
    filter_parts = []
    cur_sec = 0.20  # pequeño respiro al inicio

    for idx, sc in enumerate(SCENES):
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
        filter_parts.append(
            f"[{idx}:a]adelay={delay_ms}:all=1,volume=1.18[a{idx}]"
        )
        cur_sec = end_sec

    total_dur = cur_sec
    total_frames = int(math.ceil(total_dur * FPS))

    # Ajustar último endFrame exactamente al total
    last_id = SCENES[-1]["id"]
    timeline_scenes[last_id]["endFrame"] = total_frames

    # Asegurar continuidad exacta sin huecos entre escenas
    prev_end = 0
    for sc in SCENES:
        info = timeline_scenes[sc["id"]]
        info["startFrame"] = prev_end
        info["durationFrames"] = max(30, info["endFrame"] - prev_end)
        prev_end = info["endFrame"]

    # Generar cama SFX + pulso y mezclar con todas las pistas de voz
    sfx_wav = "public/voice/sfx_bed.wav"
    make_sfx_bed(total_dur, cut_times, sfx_wav)
    bed_idx = len(SCENES)
    inputs.extend(["-i", sfx_wav])
    filter_parts.append(f"[{bed_idx}:a]volume=0.85[bed]")

    mix_labels = "".join(f"[a{i}]" for i in range(len(SCENES))) + "[bed]"
    filter_parts.append(
        f"{mix_labels}amix=inputs={len(SCENES)+1}:duration=longest:dropout_transition=0:normalize=0,alimiter=limit=0.95[out]"
    )

    out_master = "public/voice_master.wav"
    cmd = [
        "ffmpeg",
        "-y",
        "-v",
        "error",
        *inputs,
        "-filter_complex",
        ";".join(filter_parts),
        "-map",
        "[out]",
        "-ar",
        str(SR),
        "-ac",
        "2",
        "-t",
        f"{total_dur:.3f}",
        out_master,
    ]
    subprocess.run(cmd, check=True)

    os.makedirs("src/data", exist_ok=True)
    tl = {
        "fps": FPS,
        "totalFrames": total_frames,
        "totalSeconds": round(total_dur, 2),
        "voice": VOICE,
        "scenes": timeline_scenes,
    }
    with open("src/data/timeline.json", "w") as f:
        json.dump(tl, f, indent=2)

    print("TIMELINE OK:", json.dumps(tl, indent=2))


if __name__ == "__main__":
    main()

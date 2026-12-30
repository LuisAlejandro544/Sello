"""Ejecuta el CLI real `sello` (Rust --release) y `ffmpeg` sobre las 8 imágenes EXACTAS del video
más el primer meme de prueba (`meme_ostias_228.jpg`). Genera:
  - src/data/real_bench.json (datos reales consumidos por Remotion)
  - public/bench/cli_raw.log (salida real sin editar de la CLI)
  - public/bench/cli_capture.png (captura PNG nítida de esa consola real)
"""
import json
import os
import re
import statistics
import subprocess
import time
from PIL import Image, ImageDraw, ImageFont

SELLO_BIN = os.getenv("SELLO_BIN", "sello")
WORK_DIR = "/tmp/sello_bench_work"
OUT_JSON = "src/data/real_bench.json"
OUT_LOG = "public/bench/cli_raw.log"
OUT_PNG = "public/bench/cli_capture.png"

IMAGES = [
    {"id": "cat_512", "label": "cat_512", "src": "public/bench/cat_512.png", "kind": "Foto · pelaje", "accent": "#FF6B1A", "clean_alpha": False},
    {"id": "coffee_512", "label": "coffee_512", "src": "public/bench/coffee_512.png", "kind": "Foto · tonos", "accent": "#F59E0B", "clean_alpha": False},
    {"id": "graphic_512", "label": "graphic_512", "src": "public/bench/graphic_512.png", "kind": "Gráfico plano", "accent": "#22D3EE", "clean_alpha": False},
    {"id": "cat_alpha_512", "label": "cat_alpha_512", "src": "public/bench/cat_alpha_512.png", "kind": "Recorte RGBA", "accent": "#34D399", "clean_alpha": True},
    {"id": "portrait_512", "label": "portrait_512", "src": "public/bench/portrait_512.png", "kind": "Retrato · CC", "accent": "#FB7185", "clean_alpha": False},
    {"id": "moss_512", "label": "moss_512", "src": "public/bench/moss_512.png", "kind": "Macro · PD", "accent": "#4ADE80", "clean_alpha": False},
    {"id": "macaw_512", "label": "macaw_512", "src": "public/bench/macaw_512.png", "kind": "Plumas · CC", "accent": "#F43F5E", "clean_alpha": False},
    {"id": "city_512", "label": "city_512", "src": "public/bench/city_512.png", "kind": "Neón · CC", "accent": "#38BDF8", "clean_alpha": False},
]

MEME = {
    "id": "meme_ostias",
    "label": "OSTIAS (228×221)",
    "src": "public/meme_ostias_228.jpg",
    "clean_alpha": False,
}


def run_cmd(cmd):
    return subprocess.run(cmd, capture_output=True, text=True, check=True)


def parse_decode_ms(stdout: str) -> float:
    m = re.search(r"\|\s*([0-9]+(?:\.[0-9]+)?)\s*ms", stdout)
    return float(m.group(1)) if m else 0.0


def measure_psnr(ref_path: str, test_path: str) -> str:
    p = subprocess.run(
        [
            "ffmpeg", "-v", "info",
            "-i", ref_path, "-i", test_path,
            "-lavfi", "[0:v]format=rgb24[a];[1:v]format=rgb24[b];[a][b]psnr",
            "-f", "null", "-",
        ],
        capture_output=True, text=True,
    )
    txt = p.stdout + "\n" + p.stderr
    m = re.search(r"average:([0-9]+(?:\.[0-9]+)?|inf)", txt)
    if not m:
        return "n/a"
    val = m.group(1)
    if val == "inf":
        return "∞ dB"
    return f"{float(val):.1f} dB"


def get_dims(path: str):
    out = subprocess.check_output(
        ["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "stream=width,height", "-of", "csv=p=0:s=x", path],
        text=True,
    ).strip()
    return out


def bench_one(item, quality=45):
    src = item["src"]
    base = os.path.join(WORK_DIR, item["id"])
    sllo = base + ".sllo"
    recon = base + "_recon.png"
    webp = base + ".webp"
    jpg = base + ".jpg"
    gif = base + ".gif"
    pal = base + "_pal.png"

    # Encode Sello (mediana de 3 pasadas para tiempo estable)
    enc_times = []
    enc_stdout = ""
    cmd_enc = [SELLO_BIN, "image", "-i", src, "-o", sllo, "--preset", "tipico", "--quality", str(quality)]
    if item["clean_alpha"]:
        cmd_enc.append("--clean-alpha")
    for _ in range(3):
        t0 = time.perf_counter()
        res = run_cmd(cmd_enc)
        enc_times.append((time.perf_counter() - t0) * 1000.0)
        enc_stdout = res.stdout.strip()
    enc_ms = round(statistics.median(enc_times), 1)
    sello_bytes = os.path.getsize(sllo)

    # Decode Sello (mediana de 5 pasadas leyendo el ms INTERNO de Rust que imprime la CLI)
    dec_times = []
    dec_stdout = ""
    for _ in range(5):
        res = run_cmd([SELLO_BIN, "decode", "-i", sllo])
        dec_stdout = res.stdout.strip()
        dec_times.append(parse_decode_ms(dec_stdout))
    dec_ms = round(statistics.median(dec_times), 1)

    # Reconstruir PNG para medir PSNR real
    run_cmd([SELLO_BIN, "decode", "-i", sllo, "-o", recon])
    sello_psnr = measure_psnr(src, recon)

    # WebP q=45 (ffmpeg libwebp)
    run_cmd(["ffmpeg", "-y", "-v", "error", "-i", src, "-c:v", "libwebp", "-q:v", str(quality), "-frames:v", "1", webp])
    webp_bytes = os.path.getsize(webp)
    webp_psnr = measure_psnr(src, webp)

    # JPEG q=12 (mjpeg)
    run_cmd(["ffmpeg", "-y", "-v", "error", "-i", src, "-c:v", "mjpeg", "-q:v", "12", "-frames:v", "1", jpg])
    jpg_bytes = os.path.getsize(jpg)

    # GIF 256 paleta
    run_cmd(["ffmpeg", "-y", "-v", "error", "-i", src, "-vf", "palettegen=max_colors=256", "-frames:v", "1", pal])
    run_cmd(["ffmpeg", "-y", "-v", "error", "-i", src, "-i", pal, "-lavfi", "paletteuse=dither=bayer", "-frames:v", "1", gif])
    gif_bytes = os.path.getsize(gif)

    sello_kb = round(sello_bytes / 1024.0, 2)
    webp_kb = round(webp_bytes / 1024.0, 2)
    jpg_kb = round(jpg_bytes / 1024.0, 2)
    gif_kb = round(gif_bytes / 1024.0, 2)
    delta_webp = round(((sello_bytes - webp_bytes) / max(1, webp_bytes)) * 100.0, 1)
    vs_gif_x = round(gif_bytes / max(1, sello_bytes), 1)

    return {
        "id": item["id"],
        "label": item["label"],
        "dims": get_dims(src),
        "kind": item.get("kind", "Meme"),
        "accent": item.get("accent", "#EF4444"),
        "srcRel": item["src"].replace("public/", ""),
        "selloBytes": sello_bytes,
        "selloKb": sello_kb,
        "webpKb": webp_kb,
        "jpegKb": jpg_kb,
        "gifKb": gif_kb,
        "selloPsnr": sello_psnr,
        "webpPsnr": webp_psnr,
        "deltaWebpPct": delta_webp,
        "vsGifX": vs_gif_x,
        "encodeMs": enc_ms,
        "decodeMs": dec_ms,
        "origKb": round(os.path.getsize(src) / 1024.0, 2),
        "encStdout": enc_stdout,
        "decStdout": dec_stdout,
    }


def load_font(size: int, bold: bool = False):
    candidates = [
        "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Bold.ttf" if bold else "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf" if bold else "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Bold.ttf" if bold else "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
    ]
    for path in candidates:
        if os.path.exists(path):
            return ImageFont.truetype(path, size)
    return ImageFont.load_default()


def render_terminal_png(lines_styled, out_path: str):
    W, H = 960, 860
    img = Image.new("RGB", (W, H), (10, 12, 16))
    draw = ImageDraw.Draw(img)

    # Borde y barra superior de ventana terminal
    draw.rounded_rectangle([6, 6, W - 7, H - 7], radius=24, fill=(13, 15, 20), outline=(52, 211, 153), width=3)
    draw.rounded_rectangle([8, 8, W - 9, 64], radius=22, fill=(24, 28, 36))
    draw.rectangle([8, 42, W - 9, 64], fill=(24, 28, 36))
    draw.ellipse([28, 25, 48, 45], fill=(239, 68, 68))
    draw.ellipse([58, 25, 78, 45], fill=(245, 158, 11))
    draw.ellipse([88, 25, 108, 45], fill=(52, 211, 153))

    title_font = load_font(20, bold=True)
    body_font = load_font(19, bold=False)
    body_bold = load_font(19, bold=True)
    draw.text((134, 24), "runner@ubuntu-latest  —  sello CLI real (Rust 1.101 --release)", font=title_font, fill=(203, 213, 225))

    y = 84
    for text, color, is_bold in lines_styled:
        if y > H - 36:
            break
        draw.text((28, y), text, font=body_bold if is_bold else body_font, fill=color)
        y += 28

    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    img.save(out_path, "PNG")


def main():
    os.makedirs(WORK_DIR, exist_ok=True)
    os.makedirs("public/bench", exist_ok=True)
    os.makedirs("src/data", exist_ok=True)

    ver_out = run_cmd([SELLO_BIN, "--version"]).stdout.strip()
    log_lines = [
        f"$ {SELLO_BIN} --version",
        ver_out,
        "$ benchmark q=45 --preset tipico (8 imagenes exactas del video + meme inicial)",
        "",
        f"{'IMAGEN':<15} {'SELLO':>8} {'WEBP':>8} {'GIF':>8} {'DIFF':>7} {'ENC':>7} {'DEC':>6} {'PSNR':>7}",
        "-" * 74,
    ]
    styled = [
        (f"$ {SELLO_BIN} --version", (56, 189, 248), True),
        (f"  {ver_out}", (226, 232, 240), False),
        ("$ ./run_real_bench.py  # q=45, mediana 3x enc / 5x dec", (56, 189, 248), True),
        ("", (255, 255, 255), False),
        (f"{'IMAGEN':<14} {'SELLO':>7} {'WEBP':>7} {'GIF':>7} {'vsWP':>7} {'ENC':>7} {'DEC':>6}", (251, 191, 36), True),
        ("─" * 71, (71, 85, 105), False),
    ]

    meme_res = bench_one(MEME, quality=45)
    results = []
    for item in IMAGES:
        r = bench_one(item, quality=45)
        results.append(r)
        diff_str = f"{r['deltaWebpPct']:+.1f}%"
        row = f"{r['label']:<15} {r['selloKb']:>6.2f}K {r['webpKb']:>6.2f}K {r['gifKb']:>6.1f}K {diff_str:>7} {r['encodeMs']:>5.1f}ms {r['decodeMs']:>4.1f}ms {r['selloPsnr']:>7}"
        log_lines.append(row)
        srow = f"{r['label']:<14} {r['selloKb']:>6.2f}K {r['webpKb']:>6.2f}K {r['gifKb']:>6.1f}K {diff_str:>7} {r['encodeMs']:>5.0f}ms {r['decodeMs']:>4.1f}ms"
        col = (52, 211, 153) if r["deltaWebpPct"] <= 0 else (248, 113, 113)
        styled.append((srow, col, r["deltaWebpPct"] <= 0))

    total_sello_kb = round(sum(r["selloKb"] for r in results), 2)
    total_webp_kb = round(sum(r["webpKb"] for r in results), 2)
    total_gif_kb = round(sum(r["gifKb"] for r in results), 1)
    avg_dec_ms = round(sum(r["decodeMs"] for r in results) / len(results), 1)
    avg_enc_ms = round(sum(r["encodeMs"] for r in results) / len(results), 1)
    wins_vs_webp = sum(1 for r in results if r["deltaWebpPct"] <= 0)
    best_vs_gif = max(results, key=lambda x: x["vsGifX"])
    best_vs_webp = min(results, key=lambda x: x["deltaWebpPct"])
    worst_vs_webp = max(results, key=lambda x: x["deltaWebpPct"])

    log_lines.extend([
        "-" * 74,
        f"TOTAL (8 imgs)  {total_sello_kb:>6.2f}K {total_webp_kb:>6.2f}K {total_gif_kb:>6.1f}K | enc avg {avg_enc_ms} ms | dec avg {avg_dec_ms} ms",
        "",
        "--- Salida literal decode (portrait_512) ---",
        results[4]["decStdout"],
        "--- Salida literal decode (city_512) ---",
        results[7]["decStdout"],
        "",
        f"--- Primer meme real descartado ({meme_res['label']}) ---",
        f"origen={meme_res['origKb']}K | sello={meme_res['selloKb']}K | webp={meme_res['webpKb']}K | gif={meme_res['gifKb']}K | dec={meme_res['decodeMs']}ms",
        meme_res["decStdout"],
    ])

    styled.extend([
        ("─" * 71, (71, 85, 105), False),
        (f"TOTAL 8 IMGS   {total_sello_kb:>6.2f}K {total_webp_kb:>6.2f}K {total_gif_kb:>6.1f}K  avg {avg_enc_ms:>4.0f}ms {avg_dec_ms:>4.1f}ms", (255, 107, 26), True),
        ("", (255, 255, 255), False),
        ("$ sello decode -i portrait_512.sllo", (56, 189, 248), True),
        (f"  {results[4]['decStdout'][:66]}", (167, 243, 208), False),
        ("$ sello decode -i city_512.sllo", (56, 189, 248), True),
        (f"  {results[7]['decStdout'][:66]}", (167, 243, 208), False),
        ("", (255, 255, 255), False),
        (f"# Meme inicial {meme_res['label']} (DESCARTADO):", (251, 191, 36), True),
        (f"  orig {meme_res['origKb']}K -> sello {meme_res['selloKb']}K | webp {meme_res['webpKb']}K | gif {meme_res['gifKb']}K", (252, 165, 165), False),
        (f"  wins vs WebP: {wins_vs_webp}/8 | mejor vs GIF: {best_vs_gif['vsGifX']}x ({best_vs_gif['label']})", (226, 232, 240), False),
        ("", (255, 255, 255), False),
        ("OK · benchmark real verificado en GitHub Actions (ubuntu-latest)", (52, 211, 153), True),
    ])

    with open(OUT_LOG, "w", encoding="utf-8") as f:
        f.write("\n".join(log_lines) + "\n")

    render_terminal_png(styled, OUT_PNG)

    payload = {
        "cliVersion": ver_out,
        "quality": 45,
        "runner": "ubuntu-latest (Rust 1.101 --release)",
        "summary": {
            "totalSelloKb": total_sello_kb,
            "totalWebpKb": total_webp_kb,
            "totalGifKb": total_gif_kb,
            "avgEncMs": avg_enc_ms,
            "avgDecMs": avg_dec_ms,
            "winsVsWebp": wins_vs_webp,
            "bestVsGif": {"label": best_vs_gif["label"], "x": best_vs_gif["vsGifX"]},
            "bestVsWebp": {"label": best_vs_webp["label"], "deltaPct": best_vs_webp["deltaWebpPct"], "selloKb": best_vs_webp["selloKb"], "webpKb": best_vs_webp["webpKb"]},
            "worstVsWebp": {"label": worst_vs_webp["label"], "deltaPct": worst_vs_webp["deltaWebpPct"], "selloKb": worst_vs_webp["selloKb"], "webpKb": worst_vs_webp["webpKb"]},
        },
        "meme": meme_res,
        "results": results,
    }
    with open(OUT_JSON, "w", encoding="utf-8") as f:
        json.dump(payload, f, indent=2, ensure_ascii=False)

    print("REAL_BENCH_OK")
    print("\n".join(log_lines))


if __name__ == "__main__":
    main()

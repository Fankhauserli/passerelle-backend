#!/usr/bin/env python3
"""Generate multi-speaker Passerelle 2027 podcast MP3s via Gemini TTS.

Reads JSON dialogue scripts (`[{"speaker": "LINA"|"ALEX", "text": "..."}]`),
splits each episode into resumable chunks, calls Gemini's `generateContent`
endpoint with `multiSpeakerVoiceConfig`, automatically adapts between
per-part `speechMetadata.speaker` (Gemini 3.8 TTS models) and inline
`SPEAKER: text` dialogue (Gemini 3.1 / 2.5 preview TTS models), rotates
across `--models` on HTTP 429 / quota exhaustion, normalizes loudness with
`ffmpeg` (`loudnorm=I=-16:TP=-1.5:LRA=11`), and writes 128 kbps MP3 files
matching the script stems.

Security:
  - Reads GEMINI_API_KEY (or GOOGLE_API_KEY) from the environment only.
  - Sends the key in the `x-goog-api-key` HTTP header; never puts it in URLs or logs.
"""

from __future__ import annotations

import argparse
import base64
import concurrent.futures
import json
import os
import random
import re
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
import wave
from pathlib import Path
from typing import Any

DEFAULT_SCRIPTS_DIR = Path("/home/fankhauserli/Work/Obsidian/Pasarelle/10_Podcasts/Skripte_JSON")
DEFAULT_MODELS = "gemini-3.8-flash-tts"
DEFAULT_API_BASE = "https://generativelanguage.googleapis.com/v1beta"
RETRYABLE_HTTP_CODES = {429, 500, 502, 503, 504}

_print_lock = threading.Lock()
_model_lock = threading.Lock()


def log(msg: str) -> None:
    with _print_lock:
        print(msg, flush=True)


def get_api_key() -> str:
    key = os.environ.get("GEMINI_API_KEY") or os.environ.get("GOOGLE_API_KEY") or ""
    key = key.strip()
    if not key:
        raise SystemExit("ERROR: Set GEMINI_API_KEY or GOOGLE_API_KEY in the environment.")
    return key


def parse_sample_rate(mime_type: str, default: int = 24000) -> int:
    m = re.search(r"rate=(\d+)", mime_type or "")
    return int(m.group(1)) if m else default


def is_valid_wav(path: Path) -> bool:
    if not path.exists() or path.stat().st_size < 1024:
        return False
    try:
        with wave.open(str(path), "rb") as wf:
            return wf.getnframes() > 0 and wf.getframerate() > 0
    except Exception:
        return False


def write_audio_as_wav(raw_bytes: bytes, mime_type: str, dest: Path) -> None:
    tmp = dest.with_suffix(".tmp")
    mime_lower = (mime_type or "").lower()
    if "wav" in mime_lower or raw_bytes[:4] == b"RIFF":
        tmp.write_bytes(raw_bytes)
    else:
        sample_rate = parse_sample_rate(mime_type, default=24000)
        with wave.open(str(tmp), "wb") as wf:
            wf.setnchannels(1)
            wf.setsampwidth(2)
            wf.setframerate(sample_rate)
            wf.writeframes(raw_bytes)
    if not is_valid_wav(tmp):
        tmp.unlink(missing_ok=True)
        raise ValueError(f"Decoded audio is not a valid WAV ({len(raw_bytes)} bytes, mime={mime_type!r})")
    tmp.replace(dest)


def default_schema_for_model(model: str) -> str:
    """Return 'metadata' for Gemini 3.8 TTS models, 'inline' for 3.1/2.5 preview TTS."""
    return "metadata" if "3.8" in model else "inline"


def build_payload(
    turns: list[dict[str, str]],
    voice_map: dict[str, str],
    schema_mode: str,
) -> dict[str, Any]:
    if schema_mode == "metadata":
        parts = [
            {"text": t["text"], "speechMetadata": {"speaker": t["speaker"]}}
            for t in turns
        ]
    else:
        dialogue = "\n".join(f"{t['speaker']}: {t['text']}" for t in turns)
        parts = [{"text": dialogue}]

    speaker_voice_configs = [
        {
            "speaker": speaker,
            "voiceConfig": {"prebuiltVoiceConfig": {"voiceName": voice_name}},
        }
        for speaker, voice_name in voice_map.items()
    ]
    return {
        "contents": [{"parts": parts}],
        "generationConfig": {
            "responseModalities": ["AUDIO"],
            "speechConfig": {
                "multiSpeakerVoiceConfig": {
                    "speakerVoiceConfigs": speaker_voice_configs,
                }
            },
        },
    }


def is_daily_quota_error(http_code: int, err_body: str) -> bool:
    if http_code != 429:
        return False
    low = err_body.lower()
    return "per_day" in low or "perday" in low or "requests per day" in low


def fetch_chunk_audio(
    *,
    api_key: str,
    api_base: str,
    models: list[str],
    exhausted_models: set[str],
    model_modes: dict[str, str],
    turns: list[dict[str, str]],
    voice_map: dict[str, str],
    dest: Path,
    label: str,
    max_retries: int,
    timeout: int,
) -> tuple[str, float, int, str]:
    if is_valid_wav(dest):
        with wave.open(str(dest), "rb") as wf:
            dur = wf.getnframes() / float(wf.getframerate())
        return (label, dur, dest.stat().st_size, "cached")

    dest.parent.mkdir(parents=True, exist_ok=True)
    last_err: Exception | None = None

    attempt = 0
    while attempt < max_retries:
        with _model_lock:
            available = [m for m in models if m not in exhausted_models]
        if not available:
            raise last_err or RuntimeError("All configured TTS models exhausted quota.")

        model = available[attempt % len(available)]
        with _model_lock:
            schema_mode = model_modes.setdefault(model, default_schema_for_model(model))

        url = f"{api_base.rstrip('/')}/models/{model}:generateContent"
        payload_bytes = json.dumps(build_payload(turns, voice_map, schema_mode)).encode("utf-8")
        req = urllib.request.Request(
            url,
            data=payload_bytes,
            headers={
                "Content-Type": "application/json",
                "x-goog-api-key": api_key,
            },
            method="POST",
        )
        t0 = time.monotonic()
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                body = json.loads(resp.read().decode("utf-8"))
        except urllib.error.HTTPError as e:
            err_body = e.read().decode("utf-8", errors="replace")[:1500]
            last_err = RuntimeError(f"[{model}] HTTP {e.code}: {err_body}")

            # Auto-switch schema mode if the model rejects speechMetadata or demands it.
            if e.code == 400 and "speech metadata is not supported" in err_body.lower() and schema_mode == "metadata":
                with _model_lock:
                    model_modes[model] = "inline"
                log(f"  [schema] {model} -> inline mode")
                continue
            if e.code == 400 and "must specify speech_metadata.speaker" in err_body.lower() and schema_mode == "inline":
                with _model_lock:
                    model_modes[model] = "metadata"
                log(f"  [schema] {model} -> metadata mode")
                continue

            if is_daily_quota_error(e.code, err_body):
                with _model_lock:
                    newly = model not in exhausted_models
                    exhausted_models.add(model)
                    remaining = [m for m in models if m not in exhausted_models]
                if newly:
                    log(f"  [quota] {model} hit daily limit -> rotating (remaining: {remaining or 'NONE'})")
                if remaining:
                    continue
                raise last_err from None

            attempt += 1
            if e.code not in RETRYABLE_HTTP_CODES or attempt >= max_retries:
                if e.code == 404 or e.code == 403:
                    with _model_lock:
                        exhausted_models.add(model)
                        remaining = [m for m in models if m not in exhausted_models]
                    log(f"  [skip] {model} HTTP {e.code} -> rotating (remaining: {remaining or 'NONE'})")
                    if remaining:
                        attempt -= 1
                        continue
                raise last_err from None

            delay = min(60.0, (2 ** min(attempt, 5)) * 1.5) + random.uniform(0.5, 2.5)
            log(f"  [retry {attempt}/{max_retries}] {label} ({model}) HTTP {e.code}, sleeping {delay:.1f}s")
            time.sleep(delay)
            continue
        except (urllib.error.URLError, TimeoutError, OSError) as e:
            attempt += 1
            last_err = RuntimeError(f"[{model}] Network error: {e}")
            if attempt >= max_retries:
                raise last_err from None
            delay = min(45.0, (2 ** min(attempt, 5)) * 1.5) + random.uniform(0.5, 2.0)
            log(f"  [retry {attempt}/{max_retries}] {label} ({model}) network error ({e}), sleeping {delay:.1f}s")
            time.sleep(delay)
            continue

        elapsed = time.monotonic() - t0
        candidates = body.get("candidates") or []
        if not candidates:
            attempt += 1
            last_err = RuntimeError(f"[{model}] Empty candidates: {str(body)[:300]}")
            if attempt >= max_retries:
                raise last_err
            delay = min(45.0, (2 ** min(attempt, 5)) * 2.0)
            log(f"  [retry {attempt}/{max_retries}] {label} ({model}) empty candidates, sleeping {delay:.1f}s")
            time.sleep(delay)
            continue

        cand = candidates[0]
        finish_reason = cand.get("finishReason")
        parts = (cand.get("content") or {}).get("parts") or []
        audio_part = next((p for p in parts if "inlineData" in p), None)
        if not audio_part:
            attempt += 1
            last_err = RuntimeError(f"[{model}] No inlineData audio part (finishReason={finish_reason!r})")
            if attempt >= max_retries:
                raise last_err
            delay = min(45.0, (2 ** min(attempt, 5)) * 2.0)
            log(f"  [retry {attempt}/{max_retries}] {label} ({model}) missing audio part, sleeping {delay:.1f}s")
            time.sleep(delay)
            continue

        inline = audio_part["inlineData"]
        mime = inline.get("mimeType", "")
        raw_bytes = base64.b64decode(inline.get("data", ""))
        try:
            write_audio_as_wav(raw_bytes, mime, dest)
        except Exception as e:
            attempt += 1
            last_err = e
            if attempt >= max_retries:
                raise
            delay = min(45.0, (2 ** min(attempt, 5)) * 2.0)
            log(f"  [retry {attempt}/{max_retries}] {label} ({model}) invalid audio ({e}), sleeping {delay:.1f}s")
            time.sleep(delay)
            continue

        with wave.open(str(dest), "rb") as wf:
            dur = wf.getnframes() / float(wf.getframerate())
        log(
            f"  [ok] {label} [{model}]: {dur:.1f}s audio in {elapsed:.1f}s "
            f"({len(turns)} turns, {dest.stat().st_size // 1024} KiB, finish={finish_reason})"
        )
        return (label, dur, dest.stat().st_size, model)

    raise last_err or RuntimeError(f"Failed to generate {label}")


def concat_episode_to_mp3(chunk_paths: list[Path], out_mp3: Path) -> float:
    out_mp3.parent.mkdir(parents=True, exist_ok=True)
    tmp_mp3 = out_mp3.with_suffix(".tmp.mp3")
    with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False, encoding="utf-8") as tf:
        concat_list = Path(tf.name)
        for p in chunk_paths:
            escaped = str(p.resolve()).replace("'", "'\\''")
            tf.write(f"file '{escaped}'\n")
    try:
        cmd = [
            "ffmpeg",
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "concat",
            "-safe",
            "0",
            "-i",
            str(concat_list),
            "-af",
            "loudnorm=I=-16:TP=-1.5:LRA=11",
            "-ar",
            "24000",
            "-ac",
            "1",
            "-c:a",
            "libmp3lame",
            "-b:a",
            "128k",
            str(tmp_mp3),
        ]
        subprocess.run(cmd, check=True)
        tmp_mp3.replace(out_mp3)
    finally:
        concat_list.unlink(missing_ok=True)
        tmp_mp3.unlink(missing_ok=True)

    probe = subprocess.run(
        [
            "ffprobe",
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            str(out_mp3),
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    return float(probe.stdout.strip())


def chunk_turns(turns: list[dict[str, str]], chunk_size: int) -> list[list[dict[str, str]]]:
    return [turns[i : i + chunk_size] for i in range(0, len(turns), chunk_size)]


def parse_args() -> argparse.Namespace:
    p = argparse.ArgumentParser(description="Generate Passerelle 2027 podcasts via Gemini TTS.")
    p.add_argument("--scripts-dir", type=Path, default=DEFAULT_SCRIPTS_DIR)
    p.add_argument("--output-dir", type=Path, required=True)
    p.add_argument("--work-dir", type=Path, required=True)
    p.add_argument(
        "--models",
        default=DEFAULT_MODELS,
        help="Comma-separated Gemini TTS model priority list (rotates on 429/quota exhaustion).",
    )
    p.add_argument(
        "--model",
        default="",
        help="Deprecated single-model alias for --models.",
    )
    p.add_argument("--api-base", default=DEFAULT_API_BASE)
    p.add_argument("--chunk-size", type=int, default=12)
    p.add_argument("--concurrency", type=int, default=4)
    p.add_argument("--max-retries", type=int, default=10)
    p.add_argument("--timeout", type=int, default=180)
    p.add_argument("--voice-lina", default="Kore")
    p.add_argument("--voice-alex", default="Puck")
    p.add_argument(
        "--episodes",
        default="",
        help="Optional comma-separated episode prefixes to process (e.g. EP01,EP02).",
    )
    p.add_argument(
        "--force-concat",
        action="store_true",
        help="Re-run ffmpeg concatenation even if output MP3 already exists.",
    )
    return p.parse_args()


def main() -> int:
    args = parse_args()
    api_key = get_api_key()
    voice_map = {"LINA": args.voice_lina, "ALEX": args.voice_alex}

    raw_models = args.model.strip() or args.models.strip()
    models = [m.strip() for m in raw_models.split(",") if m.strip()]
    if not models:
        raise SystemExit("ERROR: Provide at least one model via --models.")

    ep_filters = [x.strip().upper() for x in args.episodes.split(",") if x.strip()]
    script_files = sorted(args.scripts_dir.glob("*.json"))
    if ep_filters:
        script_files = [
            f for f in script_files if any(f.name.upper().startswith(pfx) for pfx in ep_filters)
        ]
    if not script_files:
        raise SystemExit(f"ERROR: No JSON scripts matched in {args.scripts_dir}")

    chunks_root = args.work_dir / "chunks"
    chunks_root.mkdir(parents=True, exist_ok=True)
    args.output_dir.mkdir(parents=True, exist_ok=True)

    episodes: list[tuple[Path, list[Path]]] = []
    pending_jobs: list[dict[str, Any]] = []
    skipped_chunks = 0

    for sf in script_files:
        stem = sf.stem
        turns = json.loads(sf.read_text(encoding="utf-8"))
        for t in turns:
            if t["speaker"] not in voice_map:
                raise SystemExit(f"ERROR: Unknown speaker {t['speaker']!r} in {sf.name}")
        chunks = chunk_turns(turns, args.chunk_size)
        chunk_paths: list[Path] = []
        for idx, chunk in enumerate(chunks):
            cpath = chunks_root / stem / f"chunk_{idx:03d}.wav"
            chunk_paths.append(cpath)
            if is_valid_wav(cpath):
                skipped_chunks += 1
            else:
                pending_jobs.append(
                    {
                        "label": f"{stem[:4]}#{idx:02d}/{len(chunks):02d}",
                        "turns": chunk,
                        "dest": cpath,
                    }
                )
        episodes.append((sf, chunk_paths))

    log(
        f"Models={models} episodes={len(episodes)} "
        f"pending_chunks={len(pending_jobs)} cached_chunks={skipped_chunks} "
        f"concurrency={args.concurrency} chunk_size={args.chunk_size}"
    )

    exhausted_models: set[str] = set()
    model_modes: dict[str, str] = {}
    failures: list[tuple[str, str]] = []
    if pending_jobs:
        with concurrent.futures.ThreadPoolExecutor(max_workers=args.concurrency) as pool:
            futs = {
                pool.submit(
                    fetch_chunk_audio,
                    api_key=api_key,
                    api_base=args.api_base,
                    models=models,
                    exhausted_models=exhausted_models,
                    model_modes=model_modes,
                    turns=job["turns"],
                    voice_map=voice_map,
                    dest=job["dest"],
                    label=job["label"],
                    max_retries=args.max_retries,
                    timeout=args.timeout,
                ): job["label"]
                for job in pending_jobs
            }
            for fut in concurrent.futures.as_completed(futs):
                lbl = futs[fut]
                try:
                    fut.result()
                except Exception as e:
                    log(f"  [FAIL] {lbl}: {e}")
                    failures.append((lbl, str(e)))

    if failures:
        log(f"ERROR: {len(failures)} chunk(s) failed; re-run to resume:")
        for lbl, err in failures:
            log(f"  - {lbl}: {err}")
        return 1

    log("Concatenating and normalizing episodes with ffmpeg loudnorm...")
    total_dur = 0.0
    total_bytes = 0
    for sf, chunk_paths in episodes:
        out_mp3 = args.output_dir / f"{sf.stem}.mp3"
        if out_mp3.exists() and not args.force_concat and out_mp3.stat().st_size > 100_000:
            probe = subprocess.run(
                [
                    "ffprobe",
                    "-v",
                    "error",
                    "-show_entries",
                    "format=duration",
                    "-of",
                    "default=noprint_wrappers=1:nokey=1",
                    str(out_mp3),
                ],
                check=True,
                capture_output=True,
                text=True,
            )
            dur = float(probe.stdout.strip())
            sz = out_mp3.stat().st_size
            log(f"  [cached] {out_mp3.name}: {dur:.1f}s ({sz / (1024*1024):.2f} MiB)")
        else:
            dur = concat_episode_to_mp3(chunk_paths, out_mp3)
            sz = out_mp3.stat().st_size
            log(f"  [mp3] {out_mp3.name}: {dur:.1f}s ({sz / (1024*1024):.2f} MiB)")
        total_dur += dur
        total_bytes += sz

    log(
        f"DONE: {len(episodes)} episodes, "
        f"total_duration={total_dur:.1f}s ({total_dur / 60:.1f} min / {total_dur / 3600:.2f} h), "
        f"total_size={total_bytes / (1024*1024):.2f} MiB"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())

"""Descargas de vídeo y audio desde enlaces (YouTube, X, Instagram, TikTok, Facebook, Twitch, SoundCloud…).

El trabajo lo hace yt-dlp (programa libre, licencia Unlicense) como proceso aparte; FFmpeg une las pistas de
vídeo y audio de mejor calidad y convierte el audio al formato pedido.

* Motor: se usa la copia propia de AERO Player (en la carpeta de datos, se instala y se actualiza desde la página
  oficial de yt-dlp en GitHub con su suma SHA-256) o, si no hay, la del sistema (PATH o carpeta `bin`).
* `build_args` traduce lo que elige el usuario (vídeo o audio, formato, calidad) a argumentos de yt-dlp.
* `DownloadManager` lleva la cola: como mucho dos descargas a la vez, avance, cancelación y reintento.

Nada se descarga solo: cada descarga la empieza el usuario, y el motor solo se instala o actualiza cuando lo pide.
"""

from __future__ import annotations

import hashlib
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import time
import urllib.request
from dataclasses import dataclass, field
from datetime import date
from pathlib import Path

from PySide6.QtCore import QObject, QProcess, QProcessEnvironment, QTimer, Signal

from aero import __version__
from aero.core import tools
from aero.core.paths import data_dir

# ----------------------------------------------------------------------------- sitios y enlaces
SITES = [
    ("youtube.com", "YouTube"), ("youtu.be", "YouTube"), ("music.youtube.com", "YouTube Music"),
    ("x.com", "X"), ("twitter.com", "X"), ("instagram.com", "Instagram"), ("tiktok.com", "TikTok"),
    ("facebook.com", "Facebook"), ("fb.watch", "Facebook"), ("twitch.tv", "Twitch"), ("vimeo.com", "Vimeo"),
    ("soundcloud.com", "SoundCloud"), ("reddit.com", "Reddit"), ("redd.it", "Reddit"),
    ("dailymotion.com", "Dailymotion"), ("bilibili.com", "Bilibili"), ("bandcamp.com", "Bandcamp"),
    ("threads.net", "Threads"), ("pinterest.", "Pinterest"), ("kick.com", "Kick"), ("bsky.app", "Bluesky"),
    ("archive.org", "Internet Archive"), ("mixcloud.com", "Mixcloud"), ("tumblr.com", "Tumblr"),
]
_URL = re.compile(r"https?://[^\s<>\"']+", re.IGNORECASE)


def extract_urls(text: str) -> list[str]:
    """Enlaces http(s) de un texto pegado (uno o varios, en cualquier orden), sin repetir."""
    out: list[str] = []
    for m in _URL.finditer(text or ""):
        url = m.group(0).rstrip(".,;)]}")
        if url not in out:
            out.append(url)
    return out


def site_name(url: str) -> str:
    """Nombre del sitio para mostrarlo («YouTube», «X»…); el dominio si no es uno conocido."""
    host = re.sub(r"^https?://", "", url or "", flags=re.IGNORECASE).split("/")[0].split("?")[0].lower()
    host = host.split("@")[-1].split(":")[0]
    for dom, name in sorted(SITES, key=lambda s: -len(s[0])):
        if dom.endswith("."):
            if dom in host:
                return name
        elif host == dom or host.endswith("." + dom):
            return name
    return host.removeprefix("www.")


# ----------------------------------------------------------------------------- opciones
VIDEO_FORMATS = {"mp4": "MP4", "mkv": "MKV", "webm": "WEBM"}
AUDIO_FORMATS = {"best": "Original, sin recomprimir", "mp3": "MP3", "m4a": "M4A (AAC)", "opus": "Opus",
                 "flac": "FLAC (sin pérdida)", "wav": "WAV (sin comprimir)", "ogg": "OGG Vorbis"}
VIDEO_QUALITY = [(0, "Máxima disponible"), (4320, "8K (4320p)"), (2160, "4K (2160p)"), (1440, "1440p (2K)"),
                 (1080, "1080p (Full HD)"), (720, "720p (HD)"), (480, "480p"), (360, "360p")]
AUDIO_QUALITY = [(0, "Máxima"), (320, "320 kbps"), (256, "256 kbps"), (192, "192 kbps"), (128, "128 kbps")]
LOSSLESS = {"flac", "wav", "best"}
THUMB_OK = {"mp4", "mkv", "mp3", "m4a", "flac", "opus", "ogg"}     # contenedores que admiten portada incrustada
BROWSERS = [("", "Sin iniciar sesión"), ("firefox", "Firefox"), ("edge", "Microsoft Edge"), ("chrome", "Google Chrome"),
            ("brave", "Brave"), ("opera", "Opera"), ("vivaldi", "Vivaldi"), ("safari", "Safari")]

PROG, INFO, FILE, POST = "AEROPROG|", "AEROINFO|", "AEROFILE|", "AEROPP|"
_PROG_TEMPLATE = (PROG + "%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|"
                  "%(progress.speed)s|%(progress.eta)s|%(info.vcodec)s")
_INFO_TEMPLATE = INFO + "%(title)s|%(playlist_index)s|%(n_entries)s"
_FILE_TEMPLATE = FILE + "%(filepath)s"
_POST_TEMPLATE = POST + "%(progress.postprocessor)s|%(progress.status)s"


@dataclass
class Request:
    url: str
    mode: str = "video"              # «video» o «audio»
    fmt: str = "mp4"
    quality: int = 0                 # vídeo: altura máxima; audio: kbps (0 = la máxima)
    out_dir: str = ""
    playlist: bool = False
    subtitles: bool = False
    cookies: str = ""                # navegador del que leer la sesión («firefox», «edge»…) o vacío


def build_args(req: Request, ffmpeg: str | None, temp_dir: str = "") -> list[str]:
    """Argumentos de yt-dlp (sin el programa) para una petición.

    Vídeo: las mejores pistas de vídeo y audio por separado, unidas con FFmpeg, con la resolución limitada si se
    pide; en MP4 se prefieren pistas MP4/M4A a igual resolución (más compatibles) sin renunciar a la calidad.
    Audio: la mejor pista de audio, convertida al formato pedido con la calidad máxima o el bitrate elegido; con
    «Original» se guarda tal cual, sin recomprimir.
    """
    a = ["--ignore-config", "--no-update", "--encoding", "utf-8", "--newline", "--progress",
         "--progress-template", "download:" + _PROG_TEMPLATE, "--progress-template", "postprocess:" + _POST_TEMPLATE,
         "--print", "before_dl:" + _INFO_TEMPLATE, "--print", "after_move:" + _FILE_TEMPLATE, "--no-simulate",
         "--no-mtime", "--concurrent-fragments", "4", "--retries", "10", "--fragment-retries", "10",
         "--socket-timeout", "30"]
    if os.name == "nt":
        a.append("--windows-filenames")
    a.append("--yes-playlist" if req.playlist else "--no-playlist")
    if ffmpeg:
        a += ["--ffmpeg-location", str(ffmpeg)]
    if req.cookies:
        a += ["--cookies-from-browser", req.cookies]
    if req.out_dir:
        a += ["-P", req.out_dir]
    if temp_dir:
        a += ["-P", "temp:" + temp_dir]
    name = "%(title).150B [%(id)s].%(ext)s"
    if req.playlist:
        name = "%(playlist_title,playlist_id|Lista)s/%(playlist_index|0)03d - " + name
    a += ["-o", name]
    a += ["--embed-metadata"]
    if req.mode == "audio":
        fmt = req.fmt if req.fmt in AUDIO_FORMATS else "mp3"
        a += ["-f", "ba/b"]
        if ffmpeg:
            a += ["-x", "--audio-format", fmt]
            if fmt not in LOSSLESS:
                a += ["--audio-quality", f"{req.quality}K" if req.quality else "0"]
            if fmt in THUMB_OK or fmt == "best":
                a += ["--embed-thumbnail"]
        return a
    fmt = req.fmt if req.fmt in VIDEO_FORMATS else "mp4"
    res = f"res:{req.quality}" if req.quality else "res"
    if not ffmpeg:
        # Sin FFmpeg no se pueden unir pistas: el mejor archivo que ya traiga vídeo y audio juntos
        return a + ["-f", "b", "-S", f"{res},fps"]
    if fmt == "mp4":
        a += ["-f", "bv*+ba/b", "-S", f"{res},fps,ext:mp4:m4a", "--merge-output-format", "mp4", "--remux-video", "mp4"]
    elif fmt == "webm":
        a += ["-f", "bv*+ba/b", "-S", f"{res},fps,ext:webm:webm", "--merge-output-format", "webm",
              "--recode-video", "webm"]
    else:
        a += ["-f", "bv*+ba/b", "-S", f"{res},fps", "--merge-output-format", "mkv", "--remux-video", "mkv"]
    a += ["--embed-chapters"]
    if fmt in THUMB_OK:
        a += ["--embed-thumbnail"]
    if req.subtitles:
        a += ["--write-subs", "--sub-langs", "all,-live_chat", "--embed-subs"]
    return a


# ----------------------------------------------------------------------------- salida de yt-dlp
def _num(s: str) -> float | None:
    try:
        v = float(s)
    except (TypeError, ValueError):
        return None
    return v if v >= 0 else None


def parse_progress(line: str) -> dict | None:
    """Una línea «AEROPROG|…» → {done, total, speed, eta, audio}; None si no lo es."""
    if not line.startswith(PROG):
        return None
    parts = line[len(PROG):].split("|")
    parts += [""] * (6 - len(parts))
    done, total, est, speed, eta, vcodec = parts[:6]
    return {"done": _num(done) or 0.0, "total": _num(total) or _num(est), "speed": _num(speed), "eta": _num(eta),
            "audio": vcodec.strip().lower() in ("none", "")}


ERRORS = [
    (r"sign in to confirm|login required|log in|requires? (a )?login|use --cookies|cookies-from-browser|"
     r"authentication|rate-limit reached|empty media response",
     "Este enlace pide iniciar sesión. En «Avanzado», elige el navegador donde tengas la sesión abierta."),
    (r"private video|this video is private|is private", "Es un contenido privado: no se puede descargar."),
    (r"members[- ]only|join this channel", "Este contenido es solo para miembros del canal."),
    (r"age[- ]restricted|confirm your age|inappropriate for some users",
     "Contenido con restricción de edad: inicia sesión desde «Avanzado»."),
    (r"not available in your country|geo.?restrict|blocked it in your country",
     "Este contenido no está disponible en tu país."),
    (r"video unavailable|has been removed|no longer available|does not exist|status code 404|http error 404",
     "El contenido ya no está disponible o el enlace no es correcto."),
    (r"unsupported url", "Este enlace no es de un sitio compatible."),
    (r"requested format is not available|no video formats found",
     "No hay ese formato para este enlace: prueba con «Máxima disponible» o con otro formato."),
    (r"http error 403|forbidden|signature extraction failed|unable to extract|nsig",
     "El sitio ha cambiado y el motor de descargas necesita actualizarse: pulsa «Actualizar motor»."),
    (r"ffmpeg not found|ffprobe and ffmpeg not found|ffmpeg is not installed",
     "Falta FFmpeg: indícalo en Ajustes para unir vídeo y audio o convertir el audio."),
    (r"no space left|errno 28", "No queda espacio en el disco de destino."),
    (r"permission denied|errno 13", "No se puede escribir en la carpeta de destino."),
    (r"timed out|getaddrinfo failed|connection (reset|refused|aborted)|network is unreachable|"
     r"name or service not known|temporary failure in name resolution",
     "No hay conexión con el sitio. Comprueba la conexión a internet y vuelve a intentarlo."),
    (r"live event will begin|premieres in|is_live|this live event", "Es una emisión en directo que aún no ha empezado."),
]


# Mensajes que la interfaz muestra con tr() (se recogen aquí para que estén en los catálogos de traducción)
MESSAGES = ("Falta el motor de descargas.", "Falta el motor de descargas: instálalo desde esta página.",
            "No se pudo iniciar el motor de descargas.", "El sitio tarda demasiado en responder.",
            "Respuesta inesperada del motor de descargas.", "La versión publicada del motor no incluye este sistema.",
            "La descarga del motor está dañada (la suma SHA-256 no coincide). Vuelve a intentarlo.",
            "No se pudo consultar la última versión del motor. Comprueba la conexión a internet.",
            "No se pudo descargar el motor. Comprueba la conexión a internet.", "La descarga no se ha completado.",
            "Cancelado")


def friendly_error(log: str) -> str:
    """Mensaje claro para el error de yt-dlp (en español: se traduce al mostrarlo)."""
    errs = [ln for ln in log.splitlines() if ln.startswith("ERROR:")]
    text = "\n".join(errs) or log[-1200:]
    low = text.lower()
    for pattern, msg in ERRORS:
        if re.search(pattern, low):
            return msg
    last = errs[-1][6:].strip() if errs else ""
    last = re.sub(r"^\[[^\]]+\]\s*[\w-]+:\s*", "", last)
    return last[:300] or "La descarga no se ha completado."


# ----------------------------------------------------------------------------- motor (yt-dlp)
RELEASES = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/"
_overrides: dict[str, str] = {}


def set_engine_override(path: str) -> None:
    """Ruta fija del motor (ajustes o pruebas). Puede ser un ejecutable o un script de Python."""
    if path:
        _overrides["engine"] = path
    else:
        _overrides.pop("engine", None)


def asset_name() -> str:
    """Archivo oficial de yt-dlp para este sistema (ejecutable independiente, sin Python)."""
    if sys.platform == "win32":
        return "yt-dlp.exe" if platform.machine().lower() not in ("x86", "i386", "i686") else "yt-dlp_x86.exe"
    if sys.platform == "darwin":
        return "yt-dlp_macos"
    return "yt-dlp_linux_aarch64" if platform.machine().lower() in ("aarch64", "arm64") else "yt-dlp_linux"


def managed_path() -> Path:
    """Copia propia de AERO Player: se instala y actualiza desde la aplicación."""
    return data_dir() / "tools" / ("yt-dlp.exe" if os.name == "nt" else "yt-dlp")


def find_engine() -> str | None:
    """Motor que se usará: ruta fija → copia propia → incluido con el programa o del sistema (PATH)."""
    ov = _overrides.get("engine")
    if ov and Path(ov).is_file():
        return ov
    own = managed_path()
    if own.is_file():
        return str(own)
    return tools.find_tool("yt-dlp")


def command(engine: str) -> tuple[str, list[str]]:
    """(programa, argumentos previos) para lanzar el motor; un script .py se ejecuta con este mismo Python."""
    if engine.lower().endswith(".py"):
        return sys.executable, ["-I", engine]
    return engine, []


_version_cache: dict[str, tuple[float, str]] = {}


def engine_version(engine: str | None = None) -> str:
    """Versión del motor («2026.03.17») o «» si no responde."""
    engine = engine or find_engine()
    if not engine:
        return ""
    try:
        stamp = Path(engine).stat().st_mtime
    except OSError:
        return ""
    cached = _version_cache.get(engine)
    if cached and cached[0] == stamp:
        return cached[1]
    prog, pre = command(engine)
    try:
        r = subprocess.run([prog, *pre, "--version"], capture_output=True, timeout=60, stdin=subprocess.DEVNULL,
                           creationflags=tools.CREATE_NO_WINDOW)
        ver = r.stdout.decode("utf-8", "replace").strip().splitlines()[0] if r.returncode == 0 and r.stdout else ""
    except (OSError, subprocess.SubprocessError, IndexError):
        ver = ""
    _version_cache[engine] = (stamp, ver)
    return ver


def version_age_days(version: str, today: date | None = None) -> int | None:
    """Días desde la publicación de una versión de yt-dlp (sus versiones son fechas: AAAA.MM.DD)."""
    m = re.match(r"(\d{4})\.(\d{1,2})\.(\d{1,2})", version or "")
    if not m:
        return None
    try:
        d = date(int(m.group(1)), int(m.group(2)), int(m.group(3)))
    except ValueError:
        return None
    return ((today or date.today()) - d).days


def needs_update(version: str, today: date | None = None, days: int = 45) -> bool:
    """Los sitios cambian a menudo: un motor con más de mes y medio suele fallar con YouTube."""
    age = version_age_days(version, today)
    return age is not None and age > days


def _request(url: str) -> urllib.request.Request:
    return urllib.request.Request(url, headers={"User-Agent": f"AERO-Player/{__version__}"})


def parse_sums(text: str, name: str) -> str:
    """Suma SHA-256 de `name` en un archivo de sumas («<hex>  <nombre>» por línea)."""
    for line in text.splitlines():
        parts = line.strip().split()
        if len(parts) >= 2 and parts[-1].lstrip("*") == name and re.fullmatch(r"[0-9a-fA-F]{64}", parts[0]):
            return parts[0].lower()
    return ""


def install_engine(progress=lambda done, total: None, cancelled=lambda: False, base: str = RELEASES,
                   dest: Path | None = None) -> str:
    """Descarga la última versión oficial de yt-dlp, comprueba su SHA-256 y la deja como copia propia.

    Se ejecuta en un hilo (no toca objetos de Qt). Devuelve la ruta instalada; lanza RuntimeError si algo falla
    (la copia anterior, si la había, no se toca hasta que la nueva está completa y verificada).
    """
    name = asset_name()
    dest = dest or managed_path()
    dest.parent.mkdir(parents=True, exist_ok=True)
    try:
        with urllib.request.urlopen(_request(base + "SHA2-256SUMS"), timeout=30) as r:  # noqa: S310 - URL fija
            want = parse_sums(r.read().decode("utf-8", "replace"), name)
    except OSError as e:
        raise RuntimeError("No se pudo consultar la última versión del motor. Comprueba la conexión a internet.") from e
    if not want:
        raise RuntimeError("La versión publicada del motor no incluye este sistema.")
    part = dest.with_name(dest.name + ".part")
    h = hashlib.sha256()
    try:
        with urllib.request.urlopen(_request(base + name), timeout=60) as r, open(part, "wb") as fh:  # noqa: S310
            total = int(r.headers.get("Content-Length") or 0)
            done = 0
            while True:
                if cancelled():
                    raise RuntimeError("Cancelado")
                chunk = r.read(256 * 1024)
                if not chunk:
                    break
                fh.write(chunk)
                h.update(chunk)
                done += len(chunk)
                progress(done, total)
    except OSError as e:
        part.unlink(missing_ok=True)
        raise RuntimeError("No se pudo descargar el motor. Comprueba la conexión a internet.") from e
    except RuntimeError:
        part.unlink(missing_ok=True)
        raise
    if h.hexdigest() != want:
        part.unlink(missing_ok=True)
        raise RuntimeError("La descarga del motor está dañada (la suma SHA-256 no coincide). Vuelve a intentarlo.")
    if os.name != "nt":
        part.chmod(0o755)
    os.replace(part, dest)
    _version_cache.pop(str(dest), None)
    return str(dest)


def probe(url: str, cookies: str = "", engine: str | None = None, timeout: float = 90) -> dict:
    """Datos del enlace sin descargar nada (título, autor, duración, miniatura, resoluciones disponibles).

    Se ejecuta en un hilo. Lanza RuntimeError con un mensaje claro si yt-dlp no puede leer el enlace.
    """
    engine = engine or find_engine()
    if not engine:
        raise RuntimeError("Falta el motor de descargas.")
    prog, pre = command(engine)
    args = [prog, *pre, "--ignore-config", "--no-update", "--encoding", "utf-8", "-J", "--no-playlist",
            "--flat-playlist", "--no-warnings", "--socket-timeout", "20"]
    if cookies:
        args += ["--cookies-from-browser", cookies]
    env = dict(os.environ, PYTHONIOENCODING="utf-8", PYTHONUTF8="1")
    try:
        r = subprocess.run([*args, "--", url], capture_output=True, timeout=timeout, stdin=subprocess.DEVNULL,
                           creationflags=tools.CREATE_NO_WINDOW, env=env)
    except subprocess.TimeoutExpired as e:
        raise RuntimeError("El sitio tarda demasiado en responder.") from e
    except OSError as e:
        raise RuntimeError("No se pudo iniciar el motor de descargas.") from e
    if r.returncode != 0:
        raise RuntimeError(friendly_error(r.stderr.decode("utf-8", "replace")))
    try:
        info = json.loads(r.stdout.decode("utf-8", "replace"))
    except ValueError as e:
        raise RuntimeError("Respuesta inesperada del motor de descargas.") from e
    return summarize(info)


def summarize(info: dict) -> dict:
    """Lo que se muestra antes de descargar, a partir del JSON de yt-dlp."""
    formats = info.get("formats") or []
    heights = sorted({int(f["height"]) for f in formats
                      if isinstance(f.get("height"), (int, float)) and f.get("vcodec") not in (None, "none")},
                     reverse=True)
    abrs = [float(f["abr"]) for f in formats if isinstance(f.get("abr"), (int, float))
            and f.get("vcodec") in (None, "none")]
    is_list = info.get("_type") in ("playlist", "multi_video")
    thumb = info.get("thumbnail") or ""
    if not thumb and info.get("thumbnails"):
        thumb = (info["thumbnails"][-1] or {}).get("url", "")
    has_video = bool(heights) or any(f.get("vcodec") not in (None, "none") for f in formats) or \
        (not formats and not is_list)
    return {"title": info.get("title") or info.get("id") or "", "uploader": info.get("uploader") or info.get("channel")
            or info.get("uploader_id") or "", "duration": info.get("duration") or 0, "thumbnail": thumb,
            "heights": heights, "max_height": heights[0] if heights else 0, "abr": max(abrs) if abrs else 0,
            "playlist": is_list, "entries": len(info.get("entries") or []) if is_list else 0,
            "has_video": has_video, "live": bool(info.get("is_live")), "site": info.get("extractor_key") or ""}


def fetch_bytes(url: str, limit: int = 4 * 1024 * 1024, timeout: float = 20) -> bytes:
    """Miniatura (u otro recurso pequeño) por HTTP(S); se ejecuta en un hilo."""
    if not url.lower().startswith(("http://", "https://")):
        return b""
    with urllib.request.urlopen(_request(url), timeout=timeout) as r:  # noqa: S310 - solo http(s)
        return r.read(limit)


def default_dir() -> Path:
    dl = Path.home() / "Downloads"
    return dl if dl.is_dir() else Path.home()


# ----------------------------------------------------------------------------- cola de descargas
QUEUED, RUNNING, PROCESSING, DONE, ERROR, CANCELLED = "queued", "running", "processing", "done", "error", "cancelled"
ACTIVE = {QUEUED, RUNNING, PROCESSING}
_POSTPROC = ("[Merger]", "[ExtractAudio]", "[VideoConvertor]", "[VideoRemuxer]", "[EmbedThumbnail]",
             "[Metadata]", "[FixupM3u8]", "[FixupM4a]", "[EmbedSubtitle]", "[ModifyChapters]", "[FFmpeg")


@dataclass
class Download:
    id: int
    req: Request
    title: str = ""
    site: str = ""
    state: str = QUEUED
    progress: float = 0.0             # 0–1 de la pista actual (o del conjunto en listas)
    speed: float | None = None
    eta: float | None = None
    stage: str = ""                   # «video», «audio» o «» (lo que se está bajando ahora)
    item: tuple[int, int] = (0, 0)    # (n, total) en listas de reproducción
    files: list[str] = field(default_factory=list)
    error: str = ""
    log: str = ""
    started: float = 0.0
    proc: QProcess | None = None
    tmp: str = ""
    activity: str = ""
    buf: str = ""
    cancel_flag: bool = False


class DownloadManager(QObject):
    added = Signal(int)
    changed = Signal(int)
    removed = Signal(int)
    finished = Signal(int)

    MAX_PARALLEL = 2

    def __init__(self, parent=None):
        super().__init__(parent)
        self.items: dict[int, Download] = {}
        self.order: list[int] = []
        self._next = 1
        self._finished_procs: list[QProcess] = []
        self._sched = QTimer(self)
        self._sched.setSingleShot(True)
        self._sched.setInterval(0)
        self._sched.timeout.connect(self._schedule)

    # ------------------------------------------------------------------ API
    def add(self, req: Request, title: str = "") -> int:
        d = Download(self._next, req, title=title, site=site_name(req.url))
        self._next += 1
        self.items[d.id] = d
        self.order.append(d.id)
        self.added.emit(d.id)
        self._sched.start()
        return d.id

    def cancel(self, did: int) -> None:
        d = self.items.get(did)
        if d is None or d.state not in ACTIVE:
            return
        if d.proc is None:
            self._finish(d, CANCELLED, "")
            return
        d.cancel_flag = True
        d.proc.kill()

    def cancel_all(self) -> None:
        for did in list(self.order):
            self.cancel(did)

    def retry(self, did: int) -> None:
        d = self.items.get(did)
        if d is None or d.state in ACTIVE:
            return
        d.state, d.progress, d.error, d.log, d.files, d.cancel_flag = QUEUED, 0.0, "", "", [], False
        d.speed = d.eta = None
        self.changed.emit(did)
        self._sched.start()

    def remove(self, did: int) -> None:
        d = self.items.get(did)
        if d is None or d.state in ACTIVE:
            return
        del self.items[did]
        self.order.remove(did)
        self.removed.emit(did)

    def clear_finished(self) -> None:
        for did in [i for i in self.order if self.items[i].state not in ACTIVE]:
            self.remove(did)

    def active_count(self) -> int:
        return sum(1 for d in self.items.values() if d.state in ACTIVE)

    def shutdown(self) -> None:
        """Al cerrar la aplicación: se paran las descargas en curso y se borran sus restos."""
        for d in self.items.values():
            if d.proc is not None:
                d.cancel_flag = True
                d.proc.kill()
                d.proc.waitForFinished(3000)
            if d.tmp:
                shutil.rmtree(d.tmp, ignore_errors=True)

    # ------------------------------------------------------------------ cola
    def _schedule(self) -> None:
        self._release_procs()
        running = sum(1 for d in self.items.values() if d.state in (RUNNING, PROCESSING))
        for did in self.order:
            if running >= self.MAX_PARALLEL:
                break
            d = self.items[did]
            if d.state == QUEUED and not d.cancel_flag:
                self._start(d)
                running += 1

    def _start(self, d: Download) -> None:
        engine = find_engine()
        if not engine:
            self._finish(d, ERROR, "Falta el motor de descargas: instálalo desde esta página.")
            return
        out = Path(d.req.out_dir or default_dir())
        try:
            out.mkdir(parents=True, exist_ok=True)
        except OSError:
            self._finish(d, ERROR, "No se puede escribir en la carpeta de destino.")
            return
        # Los archivos intermedios (pistas sueltas, .part) van a una carpeta propia: al cancelar se borra entera
        d.tmp = str(out / f".aero-descarga-{os.getpid()}-{d.id}")
        Path(d.tmp).mkdir(exist_ok=True)
        ffmpeg = tools.find_tool("ffmpeg")
        args = build_args(d.req, ffmpeg, d.tmp)
        prog, pre = command(engine)
        proc = QProcess(self)
        env = QProcessEnvironment.systemEnvironment()
        env.insert("PYTHONIOENCODING", "utf-8")
        env.insert("PYTHONUTF8", "1")
        proc.setProcessEnvironment(env)
        proc.setProcessChannelMode(QProcess.ProcessChannelMode.MergedChannels)
        proc.setProgram(prog)
        proc.setArguments([*pre, *args, "--", d.req.url])
        proc.readyReadStandardOutput.connect(lambda dd=d: self._read(dd))
        proc.finished.connect(lambda code, _status, dd=d: self._done(dd, code))
        proc.errorOccurred.connect(lambda err, dd=d: self._proc_error(dd, err))
        d.proc, d.state, d.started, d.cancel_flag = proc, RUNNING, time.time(), False
        from aero.core.activity import activities

        d.activity = activities().start(d.title or d.req.url, "download", cancel=lambda i=d.id: self.cancel(i))
        self.changed.emit(d.id)
        proc.start()

    def _read(self, d: Download) -> None:
        if d.proc is None:
            return
        d.buf += bytes(d.proc.readAllStandardOutput()).decode("utf-8", "replace")
        *lines, d.buf = d.buf.replace("\r", "\n").split("\n")
        touched = False
        for line in lines:
            line = line.strip()
            if not line:
                continue
            p = parse_progress(line)
            if p is not None:
                if d.state == PROCESSING:
                    d.state = RUNNING
                d.stage = "audio" if p["audio"] and d.req.mode == "video" else ("video" if d.req.mode == "video" else "")
                total = p["total"]
                d.progress = min(0.999, p["done"] / total) if total else d.progress
                d.speed, d.eta = p["speed"], p["eta"]
                touched = True
            elif line.startswith(INFO):
                title, idx, n = (line[len(INFO):].split("|") + ["", ""])[:3]
                if title and title != "NA":
                    d.title = title
                if idx.isdigit() and n.isdigit():
                    d.item = (int(idx), int(n))
                d.progress, d.state = 0.0, RUNNING
                touched = True
            elif line.startswith(FILE):
                path = line[len(FILE):].strip()
                if path and path not in d.files:
                    d.files.append(path)
                touched = True
            elif line.startswith(POST):
                if d.state != PROCESSING:
                    d.state, d.speed, d.eta = PROCESSING, None, None
                    touched = True
            else:
                d.log = (d.log + line + "\n")[-8000:]
                if line.startswith(_POSTPROC) and d.state != PROCESSING:
                    d.state, d.speed, d.eta = PROCESSING, None, None
                    touched = True
        if touched:
            if d.activity:
                from aero.core.activity import activities

                activities().update(d.activity, self.overall_of(d), d.title or None)
            self.changed.emit(d.id)

    @staticmethod
    def overall_of(d: Download) -> float:
        """Avance del conjunto: en listas, los elementos terminados cuentan entero."""
        n, total = d.item
        if total > 1 and n >= 1:
            return min(1.0, (n - 1 + d.progress) / total)
        return d.progress

    def _proc_error(self, d: Download, err) -> None:
        if err == QProcess.ProcessError.FailedToStart:
            self._finish(d, ERROR, "No se pudo iniciar el motor de descargas.")

    def _done(self, d: Download, code: int) -> None:
        proc, d.proc = d.proc, None
        if proc is not None:
            # Se libera después, fuera de su propia señal (ver `_release_procs`).
            self._finished_procs.append(proc)
            rest = bytes(proc.readAllStandardOutput()).decode("utf-8", "replace")
            if rest:
                d.buf += rest
        if d.buf:
            self._read_tail(d)
        if d.state not in ACTIVE:
            return
        if d.cancel_flag:
            self._finish(d, CANCELLED, "")
            return
        files = [f for f in d.files if Path(f).is_file()]
        if code == 0 and files:
            d.files = files
            self._finish(d, DONE, "")
        elif code == 0 and "has already been downloaded" in d.log:
            self._finish(d, DONE, "")
        else:
            self._finish(d, ERROR, friendly_error(d.log))

    def _read_tail(self, d: Download) -> None:
        """Procesa lo que quedó en el búfer al terminar el proceso (sin depender de `proc`)."""
        lines, d.buf = d.buf.replace("\r", "\n").split("\n"), ""
        for line in lines:
            line = line.strip()
            if line.startswith(FILE):
                path = line[len(FILE):].strip()
                if path and path not in d.files:
                    d.files.append(path)
            elif line and not line.startswith((PROG, INFO, POST)):
                d.log = (d.log + line + "\n")[-8000:]

    def _finish(self, d: Download, state: str, error: str) -> None:
        d.state, d.error = state, error
        if state == DONE:
            d.progress = 1.0
        d.speed = d.eta = None
        if d.tmp:
            shutil.rmtree(d.tmp, ignore_errors=True)
            d.tmp = ""
        if d.activity:
            from aero.core.activity import CANCELLED as A_CANCELLED
            from aero.core.activity import DONE as A_DONE
            from aero.core.activity import ERROR as A_ERROR
            from aero.core.activity import activities

            st = {DONE: A_DONE, ERROR: A_ERROR, CANCELLED: A_CANCELLED}[state]
            activities().finish(d.activity, st, result=d.files[0] if d.files else "", error=error)
            d.activity = ""
        self.changed.emit(d.id)
        self.finished.emit(d.id)
        self._sched.start()

    def _release_procs(self) -> None:
        """Procesos terminados: se sueltan del gestor y Python los libera (como en el conversor).

        Nunca `deleteLater()`: con PySide, borrar desde Qt un QProcess creado en Python provoca una llamada a una
        función virtual pura al destruirlo (cierre inmediato de la aplicación).
        """
        procs, self._finished_procs = self._finished_procs, []
        for p in procs:
            p.setParent(None)

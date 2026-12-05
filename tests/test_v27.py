"""1.4: descargar vídeo o audio desde enlaces (YouTube, X, Instagram, TikTok…) con yt-dlp.

Las pruebas no usan internet: un motor falso imita la salida de yt-dlp y un servidor HTTP local sirve el
«motor» que se instala.
"""

import hashlib
import http.server
import threading
import time
from datetime import date
from pathlib import Path

import pytest

FAKE = r'''
import json, pathlib, sys, time
a = sys.argv[1:]
if "--version" in a:
    print("2099.01.01")
    sys.exit(0)
url = a[-1]
if "-J" in a:
    if "fail" in url:
        sys.stderr.write("ERROR: [generic] Unsupported URL: " + url + "\n")
        sys.exit(1)
    print(json.dumps({"title": "Clip de prueba", "uploader": "AERO", "duration": 3, "thumbnail": "",
                      "formats": [{"height": 720, "vcodec": "avc1"}, {"height": 1080, "vcodec": "vp9"},
                                  {"abr": 160, "vcodec": "none"}]}))
    sys.exit(0)
if "fail" in url:
    print("ERROR: [youtube] abc: Sign in to confirm you are not a bot. Use --cookies-from-browser", flush=True)
    sys.exit(1)
home = a[a.index("-P") + 1]
temp = next(x[5:] for x in a if x.startswith("temp:"))
ext = a[a.index("--audio-format") + 1] if "-x" in a else a[a.index("--merge-output-format") + 1]
(pathlib.Path(temp) / "pista.f137.mp4.part").write_bytes(b"1")
print("AEROINFO|Clip de prueba|NA|NA", flush=True)
for i in range(1, 6):
    print(f"AEROPROG|{i * 100}|500|NA|2048|{5 - i}|avc1", flush=True)
    time.sleep(0.03)
if "slow" in url:
    time.sleep(60)
print("AEROPP|Merger|started", flush=True)
out = pathlib.Path(home) / f"Clip de prueba [abc].{ext}"
out.write_bytes(b"x" * 500)
print("AEROFILE|" + str(out), flush=True)
'''


def wait_for(app, cond, timeout=15.0):
    end = time.time() + timeout
    while time.time() < end:
        app.processEvents()
        if cond():
            return True
        time.sleep(0.02)
    return False


@pytest.fixture
def fake_engine(tmp_path):
    from aero.core import linkdl

    script = tmp_path / "fake_ytdlp.py"
    script.write_text(FAKE, encoding="utf-8")
    linkdl.set_engine_override(str(script))
    yield str(script)
    linkdl.set_engine_override("")


# ----------------------------------------------------------------------------- funciones puras
def test_links_and_sites():
    from aero.core.linkdl import extract_urls, site_name

    text = "mira https://youtu.be/abc123, y esto (https://x.com/u/status/1). Otra: https://youtu.be/abc123"
    assert extract_urls(text) == ["https://youtu.be/abc123", "https://x.com/u/status/1"]
    assert site_name("https://www.youtube.com/watch?v=1") == "YouTube"
    assert site_name("https://music.youtube.com/watch?v=1") == "YouTube Music"
    assert site_name("https://twitter.com/a/status/2") == "X"
    assert site_name("https://www.instagram.com/reel/x/") == "Instagram"
    assert site_name("https://vm.tiktok.com/ZM/") == "TikTok"
    assert site_name("https://www.notyoutube.com/v") == "notyoutube.com"
    assert site_name("https://es.pinterest.com/pin/1") == "Pinterest"


def test_video_arguments_pick_the_best_quality():
    from aero.core.linkdl import Request, build_args

    a = build_args(Request("u", "video", "mp4", 0, "C:/out"), "ffmpeg.exe", "C:/out/.t")
    assert a[a.index("-f") + 1] == "bv*+ba/b"                          # mejores pistas por separado, unidas
    assert a[a.index("-S") + 1] == "res,fps,ext:mp4:m4a"
    assert a[a.index("--merge-output-format") + 1] == "mp4"
    assert "--no-playlist" in a and "--embed-thumbnail" in a and "--embed-metadata" in a
    assert a[a.index("-P") + 1] == "C:/out" and "temp:C:/out/.t" in a
    a = build_args(Request("u", "video", "mkv", 1080, "o", playlist=True, subtitles=True, cookies="firefox"),
                   "ffmpeg", "")
    assert a[a.index("-S") + 1] == "res:1080,fps"
    assert a[a.index("--remux-video") + 1] == "mkv"
    assert "--yes-playlist" in a and "--embed-subs" in a
    assert a[a.index("--cookies-from-browser") + 1] == "firefox"
    assert "%(playlist_index|0)03d" in a[a.index("-o") + 1]
    a = build_args(Request("u", "video", "webm", 0, "o"), "ffmpeg", "")
    assert a[a.index("--recode-video") + 1] == "webm" and "--embed-thumbnail" not in a
    a = build_args(Request("u", "video", "mp4", 720, "o"), None, "")   # sin FFmpeg: un solo archivo completo
    assert a[a.index("-f") + 1] == "b" and "--merge-output-format" not in a


def test_audio_arguments():
    from aero.core.linkdl import Request, build_args

    a = build_args(Request("u", "audio", "mp3", 0, "o"), "ffmpeg", "")
    assert a[a.index("-f") + 1] == "ba/b" and "-x" in a
    assert a[a.index("--audio-format") + 1] == "mp3" and a[a.index("--audio-quality") + 1] == "0"
    a = build_args(Request("u", "audio", "m4a", 256, "o"), "ffmpeg", "")
    assert a[a.index("--audio-quality") + 1] == "256K"
    for fmt in ("flac", "wav", "best"):                                 # sin pérdida: no hay bitrate
        a = build_args(Request("u", "audio", fmt, 320, "o"), "ffmpeg", "")
        assert "--audio-quality" not in a and a[a.index("--audio-format") + 1] == fmt


def test_errors_are_explained():
    from aero.core.linkdl import friendly_error

    assert "iniciar sesión" in friendly_error("ERROR: [youtube] x: Sign in to confirm you're not a bot")
    assert "privado" in friendly_error("ERROR: [instagram] y: This video is private")
    assert "actualizarse" in friendly_error("ERROR: unable to download video data: HTTP Error 403: Forbidden")
    assert "compatible" in friendly_error("ERROR: Unsupported URL: https://example.com")
    assert friendly_error("ERROR: [x] 1: algo raro") == "algo raro"


def test_engine_version_age():
    from aero.core.linkdl import needs_update, parse_sums, version_age_days

    today = date(2026, 12, 5)
    assert version_age_days("2026.11.30", today) == 5
    assert not needs_update("2026.11.30", today)
    assert needs_update("2026.03.17", today)
    assert not needs_update("nightly", today)
    sums = "a" * 64 + "  yt-dlp.exe\n" + "b" * 64 + "  yt-dlp_linux\n"
    assert parse_sums(sums, "yt-dlp_linux") == "b" * 64
    assert parse_sums(sums, "yt-dlp_macos") == ""


def test_summary_of_a_link():
    from aero.core.linkdl import summarize

    info = summarize({"title": "T", "channel": "C", "duration": 61, "formats": [
        {"height": 2160, "vcodec": "vp9"}, {"height": 1080, "vcodec": "avc1"}, {"abr": 129.5, "vcodec": "none"}]})
    assert info["max_height"] == 2160 and info["heights"] == [2160, 1080]
    assert info["uploader"] == "C" and info["has_video"] and info["abr"] == 129.5
    song = summarize({"title": "S", "formats": [{"abr": 128, "vcodec": "none"}]})
    assert not song["has_video"] and song["max_height"] == 0
    pl = summarize({"_type": "playlist", "title": "L", "entries": [{}, {}, {}]})
    assert pl["playlist"] and pl["entries"] == 3


def test_install_engine_checks_sha256(tmp_path):
    from aero.core import linkdl

    srv = tmp_path / "srv"
    srv.mkdir()
    payload = b"motor falso " * 5000
    (srv / linkdl.asset_name()).write_bytes(payload)
    (srv / "SHA2-256SUMS").write_text(f"{hashlib.sha256(payload).hexdigest()}  {linkdl.asset_name()}\n")

    class H(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *a, **k):
            super().__init__(*a, directory=str(srv), **k)

        def log_message(self, *a):
            pass

    httpd = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
    threading.Thread(target=httpd.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{httpd.server_address[1]}/"
    try:
        seen = []
        dest = tmp_path / "tools" / "yt-dlp"
        out = linkdl.install_engine(lambda d, t: seen.append((d, t)), base=base, dest=dest)
        assert Path(out).read_bytes() == payload and seen and seen[-1][0] == len(payload)
        (srv / linkdl.asset_name()).write_bytes(payload + b"!")          # descarga dañada: no se instala
        with pytest.raises(RuntimeError, match="SHA-256"):
            linkdl.install_engine(base=base, dest=tmp_path / "otro" / "yt-dlp")
        assert not (tmp_path / "otro" / "yt-dlp").exists()
        assert Path(out).read_bytes() == payload                         # la copia buena sigue intacta
    finally:
        httpd.shutdown()


# ----------------------------------------------------------------------------- cola de descargas
def test_download_queue_with_fake_engine(qapp, tmp_path, fake_engine):
    from aero.core import linkdl

    m = linkdl.DownloadManager()
    out = tmp_path / "descargas"
    did = m.add(linkdl.Request("https://youtu.be/abc", "video", "mkv", 0, str(out)))
    d = m.items[did]
    assert d.site == "YouTube"
    assert wait_for(qapp, lambda: d.state == linkdl.DONE), (d.state, d.error, d.log)
    assert d.title == "Clip de prueba" and len(d.files) == 1 and d.files[0].endswith(".mkv")
    assert Path(d.files[0]).read_bytes() == b"x" * 500
    assert not any(p.name.startswith(".aero-descarga") for p in out.iterdir())   # sin restos

    aud = m.add(linkdl.Request("https://soundcloud.com/a/b", "audio", "flac", 0, str(out)))
    assert wait_for(qapp, lambda: m.items[aud].state == linkdl.DONE)
    assert m.items[aud].files[0].endswith(".flac")

    bad = m.add(linkdl.Request("https://youtu.be/fail", "video", "mp4", 0, str(out)))
    assert wait_for(qapp, lambda: m.items[bad].state == linkdl.ERROR)
    assert "iniciar sesión" in m.items[bad].error

    slow = m.add(linkdl.Request("https://youtu.be/slow", "video", "mp4", 0, str(out)))
    assert wait_for(qapp, lambda: m.items[slow].progress > 0.5)
    m.cancel(slow)
    assert wait_for(qapp, lambda: m.items[slow].state == linkdl.CANCELLED)
    assert not any(p.name.startswith(".aero-descarga") for p in out.iterdir())   # la carpeta temporal se borra

    m.retry(bad)
    assert m.items[bad].state in linkdl.ACTIVE
    assert wait_for(qapp, lambda: m.items[bad].state == linkdl.ERROR)
    m.clear_finished()
    assert not m.items


def test_downloads_page_in_main_window(qapp, controller, tmp_path, fake_engine):
    from aero.core import linkdl

    win = controller.show_main()
    win.navigate("downloads")
    page = win.page("downloads")
    assert win.current_page() == "downloads" and page.isVisible()
    assert wait_for(qapp, lambda: "2099.01.01" in page.engine_note.text())
    page.out_dir.setText(str(tmp_path))
    page.url.setText("Mira esto: https://www.youtube.com/watch?v=abc")
    assert wait_for(qapp, lambda: page.p_title.text() == "Clip de prueba")
    assert "hasta 1080p" in page.p_meta.text() or "1080" in page.p_meta.text()
    qualities = [page.quality.itemData(i) for i in range(page.quality.count())]
    assert 2160 not in qualities and 1080 in qualities                   # solo lo que el enlace tiene
    page.btn_audio.click()
    assert page.mode == "audio" and page.fmt.findData("flac") >= 0 and not page.subs.isVisible()
    page.fmt.setCurrentIndex(page.fmt.findData("flac"))
    assert not page.quality.isEnabled()                                   # sin pérdida: no hay bitrate
    page.btn_video.click()
    page.go.click()
    assert page.url.text() == "" and len(page.manager.items) == 1
    d = next(iter(page.manager.items.values()))
    assert d.req.mode == "video" and d.req.out_dir == str(tmp_path)
    assert wait_for(qapp, lambda: d.state == linkdl.DONE)
    _it, row = page.rows[d.id]
    assert row.play.isVisibleTo(row) and "Terminada" in row.sub.text()
    opened = []
    page.open_file.disconnect()          # el archivo falso no es un vídeo de verdad: no se abre en el reproductor
    page.open_file.connect(opened.append)
    page.open_result(d.id)
    assert opened == d.files

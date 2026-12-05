"""Descargar de internet: pega un enlace (YouTube, X, Instagram, TikTok…) y guarda el vídeo o solo el audio.

A la izquierda, el enlace con su vista previa (título, autor, duración y la mejor resolución disponible) y las
opciones: vídeo o audio, formato, calidad, subtítulos, lista entera, sesión del navegador y carpeta de destino.
A la derecha, la cola con el avance de cada descarga y botones para abrir el resultado.
"""

from __future__ import annotations

from pathlib import Path

from PySide6.QtCore import QSize, Qt, QTimer, Signal
from PySide6.QtGui import QGuiApplication, QPixmap
from PySide6.QtWidgets import (QButtonGroup, QCheckBox, QComboBox, QFileDialog, QFrame, QGridLayout, QLabel,
                               QLineEdit, QListWidget, QListWidgetItem, QProgressBar, QPushButton, QVBoxLayout,
                               QWidget)

from aero.core import linkdl, tools
from aero.core.formats import human_size, human_time
from aero.i18n import tr
from aero.ui.async_util import run_async
from aero.ui.glass import ElideLabel, GlassPanel, IconButton, h_layout, label, tm, v_layout

THUMB = QSize(192, 108)
FORMAT_TIPS = {
    "mp4": "El más compatible: se ve en cualquier móvil, televisor o programa.",
    "mkv": "Guarda las pistas tal cual, sin recomprimir: la mejor calidad posible.",
    "webm": "Formato abierto de la web (VP9 o AV1 con Opus).",
    "best": "La pista de audio original, sin recomprimir: la mejor calidad posible.",
    "mp3": "El más compatible.",
    "m4a": "AAC: muy buena calidad y compatible con los equipos de Apple.",
    "opus": "La mejor calidad para su tamaño.",
    "flac": "Sin pérdida: guarda la pista entera.",
    "wav": "Sin comprimir: los archivos ocupan mucho.",
    "ogg": "Formato libre y abierto.",
}


class _Row(QWidget):
    """Una descarga de la cola: título, estado, barra de avance y acciones."""

    def __init__(self, page: "DownloadsPage", did: int):
        super().__init__()
        self.did = did
        self.title = ElideLabel(None, Qt.TextElideMode.ElideRight)
        self.title.setStyleSheet("font-weight: 600;")
        self.sub = ElideLabel("caption", Qt.TextElideMode.ElideRight)
        # alturas fijas: el estilo (negrita, tamaño de «caption») llega después de calcular el tamaño de la fila
        self.title.setFixedHeight(22)
        self.sub.setFixedHeight(19)
        self.bar = QProgressBar()
        self.bar.setRange(0, 1000)
        self.bar.setFixedHeight(6)
        self.bar.setTextVisible(False)
        self.play = IconButton("play", "Abrir", 14, button=30)
        self.folder = IconButton("folder", "Mostrar en la carpeta", 14, button=30)
        self.cancel = IconButton("close", "Cancelar", 14, button=30)
        self.retry = IconButton("refresh", "Reintentar", 14, button=30)
        self.remove = IconButton("trash", "Quitar de la lista", 14, button=30)
        m = page.manager
        self.play.clicked.connect(lambda: page.open_result(did))
        self.folder.clicked.connect(lambda: page.reveal_result(did))
        self.cancel.clicked.connect(lambda: m.cancel(did))
        self.retry.clicked.connect(lambda: m.retry(did))
        self.remove.clicked.connect(lambda: m.remove(did))
        top = h_layout(v_layout(self.title, self.sub, spacing=0), 6, self.play, self.folder, self.cancel, self.retry,
                       self.remove, spacing=2)
        top.setStretch(0, 1)
        self.setLayout(v_layout(top, self.bar, spacing=6, margins=(10, 8, 6, 10)))

    def height_for(self, with_bar: bool) -> int:
        h = 8 + self.title.height() + self.sub.height() + 12
        return h + (12 if with_bar else 0)


class DownloadsPage(QWidget):
    message = Signal(str, str)
    open_file = Signal(str)

    def __init__(self, settings, parent=None):
        super().__init__(parent)
        self.settings = settings
        self.manager = linkdl.DownloadManager(self)
        self._token = 0
        self._info: dict | None = None
        self._info_url = ""
        self._engine = ""
        self._engine_version = ""
        self._engine_checked = False
        self._install_state: dict | None = None
        self._pending: list[tuple[linkdl.Request, str]] = []
        self.rows: dict[int, tuple[QListWidgetItem, _Row]] = {}
        self.setAcceptDrops(True)

        # ------------------------------------------------------------ panel izquierdo: enlace y opciones
        left = GlassPanel(radius=22)
        self.url = QLineEdit()
        self.url.setPlaceholderText(tr("Pega aquí un enlace de YouTube, X, Instagram, TikTok…"))
        self.url.setClearButtonEnabled(True)
        self.url.setMinimumHeight(38)
        self.url.addAction(tm().icon("link", 16), QLineEdit.ActionPosition.LeadingPosition)
        self.url.returnPressed.connect(self._download)
        paste = QPushButton(tr("Pegar"))
        paste.setIcon(tm().icon("paste", 16))
        paste.setToolTip(tr("Pegar el enlace copiado"))
        paste.setMinimumHeight(38)
        paste.clicked.connect(self._paste)
        self._probe_timer = QTimer(self)
        self._probe_timer.setSingleShot(True)
        self._probe_timer.setInterval(550)
        self._probe_timer.timeout.connect(self._probe_now)
        self.url.textChanged.connect(self._url_changed)

        # vista previa
        self.preview = QFrame()
        self.preview.setObjectName("dlPreview")
        self.preview.setStyleSheet("#dlPreview { background: rgba(127,127,127,0.10); border-radius: 14px; }")
        self.thumb = QLabel()
        self.thumb.setFixedSize(THUMB)
        self.thumb.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.thumb.setStyleSheet("background: rgba(0,0,0,0.25); border-radius: 10px;")
        self.thumb.hide()
        self.p_title = ElideLabel("h3", Qt.TextElideMode.ElideRight)
        self.p_meta = ElideLabel("muted", Qt.TextElideMode.ElideRight)
        self.p_note = label("", "caption", wrap=True)
        texts = v_layout(self.p_title, self.p_meta, self.p_note, None, spacing=4)
        pl = h_layout(self.thumb, 4, texts, spacing=12, margins=(10, 10, 12, 10))
        pl.setStretch(2, 1)
        self.preview.setLayout(pl)
        self.preview.hide()

        # vídeo o audio
        self.btn_video = QPushButton(tr("Vídeo"))
        self.btn_video.setIcon(tm().icon("video", 18))
        self.btn_audio = QPushButton(tr("Solo audio"))
        self.btn_audio.setIcon(tm().icon("music", 18))
        self.mode_group = QButtonGroup(self)
        for b in (self.btn_video, self.btn_audio):
            b.setCheckable(True)
            b.setMinimumHeight(40)
            b.setIconSize(QSize(18, 18))
            self.mode_group.addButton(b)
        self.btn_video.setChecked(settings.get("linkdl_mode") != "audio")
        self.btn_audio.setChecked(settings.get("linkdl_mode") == "audio")
        self.mode_group.buttonToggled.connect(self._mode_toggled)

        self.fmt = QComboBox()
        self.quality = QComboBox()
        self.fmt.currentIndexChanged.connect(self._fmt_changed)
        self.quality.currentIndexChanged.connect(self._quality_changed)
        self.subs = QCheckBox(tr("Incluir subtítulos"))
        self.subs.setToolTip(tr("Guarda los subtítulos del vídeo dentro del archivo (se activan desde el reproductor)."))
        self.subs.setChecked(bool(settings.get("linkdl_subs")))
        self.subs.toggled.connect(lambda on: settings.set("linkdl_subs", on))
        self.playlist = QCheckBox(tr("Descargar la lista entera"))
        self.playlist.setToolTip(tr("Si el enlace es de una lista de reproducción, descarga todos sus elementos."))
        self.playlist.hide()

        # avanzado: sesión del navegador
        self.adv_toggle = QPushButton(tr("Avanzado ▾"))
        self.adv_toggle.setProperty("kind", "flat")
        self.adv_toggle.setCheckable(True)
        self.adv = QWidget()
        self.cookies = QComboBox()
        for key, text in linkdl.BROWSERS:
            self.cookies.addItem(tr(text), key)
        i = self.cookies.findData(settings.get("linkdl_cookies") or "")
        self.cookies.setCurrentIndex(max(0, i))
        self.cookies.currentIndexChanged.connect(self._cookies_changed)
        cookie_note = label("Para contenido que pide iniciar sesión (Instagram, vídeos con restricción de edad…): "
                            "se usa la sesión que ya tengas abierta en ese navegador. Nada sale de tu equipo.",
                            "caption", wrap=True)
        self.adv.setLayout(v_layout(h_layout(label("Iniciar sesión con", "muted"), self.cookies, None), cookie_note,
                                    spacing=6))
        self.adv.hide()
        self.adv_toggle.toggled.connect(lambda on: (self.adv.setVisible(on),
                                                    self.adv_toggle.setText(tr("Avanzado ▴") if on else tr("Avanzado ▾"))))

        # destino
        self.out_dir = QLineEdit(settings.get("linkdl_dir") or str(linkdl.default_dir()))
        self.out_dir.setReadOnly(True)
        pick_out = QPushButton(tr("Cambiar…"))
        pick_out.setIcon(tm().icon("folder", 16))
        pick_out.setToolTip(tr("Elegir la carpeta donde se guardan las descargas"))
        pick_out.clicked.connect(self._pick_out)
        open_out = IconButton("external", "Abrir la carpeta de destino", 16)
        open_out.clicked.connect(lambda: tools.reveal_in_explorer(self.out_dir.text()))

        self.go = QPushButton(tr("Descargar"))
        self.go.setProperty("kind", "primary")
        self.go.setIcon(tm().icon("download", 18))
        self.go.setIconSize(QSize(18, 18))
        self.go.setMinimumHeight(44)
        self.go.clicked.connect(self._download)

        # motor
        self.engine_note = label("", "caption", wrap=True)
        self.engine_btn = QPushButton(tr("Instalar motor"))
        self.engine_btn.setIcon(tm().icon("download", 16))
        self.engine_btn.clicked.connect(lambda: self._install())
        self.engine_bar = QProgressBar()
        self.engine_bar.setRange(0, 1000)
        self.engine_bar.setFixedHeight(6)
        self.engine_bar.setTextVisible(False)
        self.engine_bar.hide()
        self._install_timer = QTimer(self)
        self._install_timer.setInterval(150)
        self._install_timer.timeout.connect(self._install_tick)
        rights = label("Descarga solo contenido tuyo o que tengas permiso para guardar.", "caption", wrap=True)

        form = QGridLayout()
        form.setHorizontalSpacing(10)
        form.setVerticalSpacing(8)
        form.addWidget(label("Formato", "muted"), 0, 0)
        form.addWidget(self.fmt, 0, 1)
        form.addWidget(label("Calidad", "muted"), 1, 0)
        form.addWidget(self.quality, 1, 1)
        form.setColumnStretch(1, 1)

        ll = QVBoxLayout(left)
        ll.setContentsMargins(20, 18, 20, 18)
        ll.setSpacing(10)
        ll.addWidget(label("YouTube, X (Twitter), Instagram, TikTok, Facebook, Twitch, Vimeo, SoundCloud, Reddit "
                           "y más de mil sitios. Puedes pegar varios enlaces a la vez.", "caption", wrap=True))
        ll.addLayout(h_layout(self.url, paste, spacing=6))
        ll.addWidget(self.preview)
        ll.addLayout(h_layout(self.btn_video, self.btn_audio, spacing=6))
        ll.addLayout(form)
        ll.addLayout(h_layout(self.subs, self.playlist, None, self.adv_toggle, spacing=12))
        ll.addWidget(self.adv)
        ll.addWidget(label("Destino", "h3"))
        ll.addLayout(h_layout(self.out_dir, pick_out, open_out))
        ll.addStretch(1)
        ll.addWidget(self.go)
        ll.addLayout(h_layout(self.engine_note, self.engine_btn, spacing=8))
        ll.addWidget(self.engine_bar)
        ll.addWidget(rights)

        # ------------------------------------------------------------ panel derecho: cola
        right = GlassPanel(radius=22)
        self.list = QListWidget()
        self.list.setFrameShape(QFrame.Shape.NoFrame)
        self.list.setSelectionMode(QListWidget.SelectionMode.NoSelection)
        self.list.setVerticalScrollMode(QListWidget.ScrollMode.ScrollPerPixel)
        self.list.setStyleSheet("QListWidget { background: transparent; } "
                                "QListWidget::item { border-radius: 12px; margin: 2px 0; "
                                "background: rgba(127,127,127,0.08); }")
        self.list.itemDoubleClicked.connect(lambda it: self.open_result(it.data(Qt.ItemDataRole.UserRole)))
        self.empty = label("Las descargas aparecerán aquí. Pega un enlace a la izquierda y pulsa «Descargar».",
                           "muted", wrap=True)
        self.empty.setAlignment(Qt.AlignmentFlag.AlignCenter)
        self.clear_done = IconButton("check", "Limpiar terminadas", 16)
        self.clear_done.clicked.connect(self.manager.clear_finished)
        self.cancel_all = IconButton("close", "Cancelar todas", 16)
        self.cancel_all.clicked.connect(self.manager.cancel_all)
        self.count = label("", "muted")
        rl = QVBoxLayout(right)
        rl.setContentsMargins(20, 18, 20, 18)
        rl.addLayout(h_layout(label("Descargas", "h2"), None, self.count, self.clear_done, self.cancel_all))
        rl.addWidget(self.empty, 1)
        rl.addWidget(self.list, 1)

        lay = h_layout(left, right, spacing=12)
        lay.setStretch(0, 5)
        lay.setStretch(1, 6)
        self.setLayout(lay)

        self.manager.added.connect(self._added)
        self.manager.changed.connect(self._changed)
        self.manager.removed.connect(self._removed)
        self.manager.finished.connect(self._finished)
        self._rebuild_options()
        self._sync_list()
        self._sync_engine()

    # ------------------------------------------------------------------ opciones
    @property
    def mode(self) -> str:
        return "audio" if self.btn_audio.isChecked() else "video"

    def _rebuild_options(self) -> None:
        audio = self.mode == "audio"
        for box in (self.fmt, self.quality):
            box.blockSignals(True)
            box.clear()
        if audio:
            for key, text in linkdl.AUDIO_FORMATS.items():
                self.fmt.addItem(tr(text), key)
            for kbps, text in linkdl.AUDIO_QUALITY:
                self.quality.addItem(tr(text), kbps)
            fmt, q = self.settings.get("linkdl_audio_fmt"), self.settings.get("linkdl_audio_q")
        else:
            for key, text in linkdl.VIDEO_FORMATS.items():
                self.fmt.addItem(text, key)
            best = (self._info or {}).get("max_height") or 0
            for h, text in linkdl.VIDEO_QUALITY:
                if h and best and h > best:
                    continue                        # resoluciones que este enlace no tiene
                t = tr(text)
                if not h and best:
                    t = tr("Máxima disponible ({v0}p)", v0=best)
                self.quality.addItem(t, h)
            fmt, q = self.settings.get("linkdl_video_fmt"), self.settings.get("linkdl_video_q")
        self.fmt.setCurrentIndex(max(0, self.fmt.findData(fmt)))
        self.quality.setCurrentIndex(max(0, self.quality.findData(q)))
        for box in (self.fmt, self.quality):
            box.blockSignals(False)
        self.subs.setVisible(not audio)
        self._sync_quality_state()
        self._fmt_tip()

    def _sync_quality_state(self) -> None:
        """En audio sin pérdida (FLAC, WAV) u «Original» no hay bitrate que elegir."""
        audio = self.mode == "audio"
        lossless = audio and self.fmt.currentData() in linkdl.LOSSLESS
        self.quality.setEnabled(not lossless)

    def _fmt_tip(self) -> None:
        self.fmt.setToolTip(tr(FORMAT_TIPS.get(self.fmt.currentData(), "")))

    def _mode_toggled(self, _btn, on: bool) -> None:
        if not on:
            return
        self.settings.set("linkdl_mode", self.mode)
        self._rebuild_options()

    def _fmt_changed(self, _i: int) -> None:
        key = "linkdl_audio_fmt" if self.mode == "audio" else "linkdl_video_fmt"
        self.settings.set(key, self.fmt.currentData())
        self._sync_quality_state()
        self._fmt_tip()

    def _quality_changed(self, _i: int) -> None:
        key = "linkdl_audio_q" if self.mode == "audio" else "linkdl_video_q"
        if self.quality.currentData() is not None:
            self.settings.set(key, self.quality.currentData())

    def _cookies_changed(self, _i: int) -> None:
        self.settings.set("linkdl_cookies", self.cookies.currentData() or "")
        if self._info is None and linkdl.extract_urls(self.url.text()):
            self._probe_timer.start()         # con la sesión puede que ahora sí se vea

    def _pick_out(self) -> None:
        d = QFileDialog.getExistingDirectory(self, tr("Carpeta de descargas"), self.out_dir.text())
        if d:
            self.out_dir.setText(d)
            self.settings.set("linkdl_dir", d)

    # ------------------------------------------------------------------ enlace y vista previa
    def _paste(self) -> None:
        text = QGuiApplication.clipboard().text()
        urls = linkdl.extract_urls(text)
        if not urls:
            self.message.emit(tr("No hay ningún enlace copiado."), "warn")
            return
        self.url.setText("\n".join(urls) if len(urls) > 1 else urls[0])

    def _url_changed(self, _text: str) -> None:
        self._token += 1
        self._info = None
        self._probe_timer.start()

    def _set_preview(self, title: str, meta: str, note: str = "") -> None:
        self.p_title.setText(title)
        self.p_meta.setText(meta)
        self.p_note.setText(note)
        self.p_note.setVisible(bool(note))
        self.preview.setVisible(bool(title or meta or note))

    def _probe_now(self) -> None:
        urls = linkdl.extract_urls(self.url.text())
        self._token += 1
        tok = self._token
        self.thumb.clear()
        self.thumb.hide()
        self.btn_video.setEnabled(True)
        if not urls:
            self._set_preview("", "")
            self.playlist.hide()
            self._rebuild_options()
            return
        if len(urls) > 1:
            self._set_preview(tr("{v0} enlaces", v0=len(urls)),
                              " · ".join(dict.fromkeys(linkdl.site_name(u) for u in urls)),
                              tr("Se descargarán todos con las mismas opciones."))
            self.playlist.hide()
            return
        url = urls[0]
        site = linkdl.site_name(url)
        self.playlist.setVisible("list=" in url)
        engine = linkdl.find_engine()
        if not engine:
            self._set_preview(site, tr("Instala el motor de descargas para ver los detalles del enlace."))
            return
        self._set_preview(site, tr("Analizando el enlace…"))
        cookies = self.cookies.currentData() or ""
        run_async(lambda: linkdl.probe(url, cookies, engine),
                  lambda info, t=tok, u=url: self._probed(t, u, info),
                  lambda err, t=tok, s=site: self._probe_failed(t, s, err), self)

    def _probed(self, tok: int, url: str, info: dict) -> None:
        if tok != self._token:
            return
        self._info, self._info_url = info, url
        site = linkdl.site_name(url)
        bits = [site]
        if info.get("uploader"):
            bits.append(info["uploader"])
        if info.get("playlist"):
            bits.append(tr("Lista de {v0} elementos", v0=info.get("entries") or "?"))
        elif info.get("duration"):
            bits.append(human_time(info["duration"]))
        if info.get("max_height"):
            bits.append(tr("hasta {v0}p", v0=info["max_height"]))
        note = ""
        if info.get("live"):
            note = tr("Es una emisión en directo: se guardará lo que se emita mientras dure la descarga.")
        if not info.get("has_video"):
            note = tr("Este enlace solo tiene audio.")
            self.btn_audio.setChecked(True)
            self.btn_video.setEnabled(False)
        self._set_preview(info.get("title") or site, " · ".join(bits), note)
        if info.get("playlist"):
            self.playlist.show()
            self.playlist.setChecked(True)
        self._rebuild_options()
        thumb = info.get("thumbnail") or ""
        if thumb:
            run_async(lambda: linkdl.fetch_bytes(thumb), lambda data, t=tok: self._show_thumb(t, data), None, self)

    def _probe_failed(self, tok: int, site: str, err: BaseException) -> None:
        if tok != self._token:
            return
        self._info = None
        self._set_preview(site, tr("No se han podido leer los detalles."), tr(str(err)))

    def _show_thumb(self, tok: int, data: bytes) -> None:
        if tok != self._token or not data:
            return
        pm = QPixmap()
        if pm.loadFromData(data):
            dpr = self.devicePixelRatioF()
            pm = pm.scaled(int(THUMB.width() * dpr), int(THUMB.height() * dpr),
                           Qt.AspectRatioMode.KeepAspectRatioByExpanding, Qt.TransformationMode.SmoothTransformation)
            x = (pm.width() - int(THUMB.width() * dpr)) // 2
            y = (pm.height() - int(THUMB.height() * dpr)) // 2
            pm = pm.copy(x, y, int(THUMB.width() * dpr), int(THUMB.height() * dpr))
            pm.setDevicePixelRatio(dpr)
            self.thumb.setPixmap(pm)
            self.thumb.show()

    # ------------------------------------------------------------------ descargar
    def requests(self) -> list[tuple[linkdl.Request, str]]:
        out = []
        for url in linkdl.extract_urls(self.url.text()):
            req = linkdl.Request(url, self.mode, self.fmt.currentData() or "", int(self.quality.currentData() or 0),
                                 self.out_dir.text(), playlist=self.playlist.isVisible() and self.playlist.isChecked(),
                                 subtitles=self.mode == "video" and self.subs.isChecked(),
                                 cookies=self.cookies.currentData() or "")
            title = (self._info or {}).get("title", "") if url == self._info_url else ""
            out.append((req, title))
        return out

    def _download(self) -> None:
        reqs = self.requests()
        if not reqs:
            self.message.emit(tr("Pega primero un enlace."), "warn")
            self.url.setFocus()
            return
        if not linkdl.find_engine():
            self._pending += reqs
            self._clear_input()
            self._install()
            return
        for req, title in reqs:
            self.manager.add(req, title)
        self._clear_input()
        self.message.emit(tr("Descarga añadida") if len(reqs) == 1 else tr("{v0} descargas añadidas", v0=len(reqs)),
                          "ok")

    def _clear_input(self) -> None:
        self.url.blockSignals(True)
        self.url.clear()
        self.url.blockSignals(False)
        self._token += 1
        self._info = None
        self._set_preview("", "")
        self.thumb.clear()
        self.thumb.hide()
        self.playlist.hide()
        self.btn_video.setEnabled(True)
        self._rebuild_options()

    # ------------------------------------------------------------------ motor
    def check_engine(self) -> None:
        """Busca el motor y su versión (en segundo plano: preguntar la versión tarda un momento)."""
        engine = linkdl.find_engine() or ""
        self._engine = engine
        if not engine:
            self._engine_version = ""
            self._sync_engine()
            return
        run_async(lambda: linkdl.engine_version(engine), lambda v, e=engine: self._got_version(e, v), None, self)

    def _got_version(self, engine: str, version: str) -> None:
        if engine == self._engine:
            self._engine_version = version
            self._engine_checked = True
            self._sync_engine()

    def _sync_engine(self) -> None:
        installing = self._install_state is not None
        self.engine_bar.setVisible(installing)
        self.engine_btn.setEnabled(not installing)
        if installing:
            self.engine_note.setText(tr("Descargando el motor de descargas (yt-dlp) de su página oficial…"))
            return
        if not linkdl.find_engine():
            self.engine_note.setText(tr("Hace falta el motor de descargas: yt-dlp, un programa libre de unos 18 MB que "
                                        "se descarga de su página oficial en GitHub."))
            self.engine_btn.setText(tr("Instalar motor"))
        else:
            ver = self._engine_version
            text = tr("Motor de descargas: yt-dlp {v0}", v0=ver) if ver else tr("Motor de descargas: yt-dlp")
            if ver and linkdl.needs_update(ver):
                text += " · " + tr("conviene actualizarlo: los sitios cambian a menudo.")
            self.engine_note.setText(text)
            self.engine_btn.setText(tr("Actualizar motor"))

    def _install(self) -> None:
        if self._install_state is not None:
            return
        state = {"done": 0, "total": 0, "cancel": False}
        self._install_state = state

        def work(st=state):
            return linkdl.install_engine(lambda d, t: st.update(done=d, total=t), lambda: st["cancel"])

        self.engine_bar.setValue(0)
        self._sync_engine()
        self._install_timer.start()
        run_async(work, self._installed, self._install_failed, self)

    def _install_tick(self) -> None:
        st = self._install_state
        if st and st["total"]:
            self.engine_bar.setValue(int(st["done"] / st["total"] * 1000))

    def _installed(self, path: str) -> None:
        self._install_state = None
        self._install_timer.stop()
        self.message.emit(tr("Motor de descargas listo"), "ok")
        self.check_engine()
        pending, self._pending = self._pending, []
        for req, title in pending:
            self.manager.add(req, title)
        if linkdl.extract_urls(self.url.text()):
            self._probe_timer.start()

    def _install_failed(self, err: BaseException) -> None:
        self._install_state = None
        self._install_timer.stop()
        self._pending.clear()
        self._sync_engine()
        self.message.emit(tr(str(err)), "error")

    # ------------------------------------------------------------------ cola
    def _added(self, did: int) -> None:
        row = _Row(self, did)
        it = QListWidgetItem()
        it.setData(Qt.ItemDataRole.UserRole, did)
        self.list.insertItem(0, it)
        self.list.setItemWidget(it, row)
        self.rows[did] = (it, row)
        self._changed(did)
        self._sync_list()

    def _status(self, d: linkdl.Download) -> str:
        fmt = (d.req.fmt or "").upper()
        if d.req.mode == "audio":
            fmt = tr("Audio") + " " + (tr("original") if d.req.fmt == "best" else fmt)
        head = " · ".join(x for x in (d.site, fmt) if x)
        if d.state == linkdl.QUEUED:
            return f"{head} · {tr('En cola')}"
        if d.state == linkdl.RUNNING:
            bits = [head]
            n, total = d.item
            if total > 1:
                bits.append(tr("{v0} de {v1}", v0=n, v1=total))
            if d.stage == "audio":
                bits.append(tr("pista de audio"))
            bits.append(f"{d.progress * 100:.0f} %")
            if d.speed:
                bits.append(f"{human_size(d.speed)}/s")
            if d.eta:
                bits.append(tr("quedan {v0}", v0=human_time(d.eta)))
            return " · ".join(bits)
        if d.state == linkdl.PROCESSING:
            what = tr("Convirtiendo el audio…") if d.req.mode == "audio" else tr("Uniendo vídeo y audio…")
            return f"{head} · {what}"
        if d.state == linkdl.DONE:
            size = sum(Path(f).stat().st_size for f in d.files if Path(f).is_file())
            n = len(d.files)
            done = tr("Terminada") if n <= 1 else tr("{v0} archivos", v0=n)
            return " · ".join(x for x in (head, done, human_size(size) if size else "") if x)
        if d.state == linkdl.CANCELLED:
            return f"{head} · {tr('Cancelada')}"
        return tr("Error: {message}", message=tr(d.error))

    def _changed(self, did: int) -> None:
        d = self.manager.items.get(did)
        pair = self.rows.get(did)
        if d is None or pair is None:
            return
        _it, row = pair
        name = d.title or (Path(d.files[0]).stem if d.files else d.req.url)
        row.title.setText(name)
        row.title.setToolTip(d.req.url)
        row.sub.setText(self._status(d))
        if d.state == linkdl.ERROR:
            row.sub.setToolTip(d.log[-1500:] or d.error)
        active = d.state in linkdl.ACTIVE
        row.bar.setVisible(active)
        if d.state == linkdl.PROCESSING:
            row.bar.setRange(0, 0)               # indeterminada mientras FFmpeg une o convierte
        else:
            row.bar.setRange(0, 1000)
            row.bar.setValue(int(self.manager.overall_of(d) * 1000))
        ok = d.state == linkdl.DONE and bool(d.files)
        row.play.setVisible(ok)
        row.folder.setVisible(ok)
        row.cancel.setVisible(active)
        row.retry.setVisible(d.state in (linkdl.ERROR, linkdl.CANCELLED))
        row.remove.setVisible(not active)
        _it.setSizeHint(QSize(0, row.height_for(active)))
        self._sync_list()

    def _removed(self, did: int) -> None:
        pair = self.rows.pop(did, None)
        if pair:
            self.list.takeItem(self.list.row(pair[0]))
        self._sync_list()

    def _finished(self, did: int) -> None:
        d = self.manager.items.get(did)
        if d is None:
            return
        if d.state == linkdl.DONE:
            self.message.emit(tr("Descarga terminada: {v0}", v0=d.title or (Path(d.files[0]).name if d.files else "")),
                              "ok")
        elif d.state == linkdl.ERROR:
            self.message.emit(tr(d.error), "error")

    def _sync_list(self) -> None:
        n = len(self.manager.items)
        active = self.manager.active_count()
        self.empty.setVisible(n == 0)
        self.list.setVisible(n > 0)
        self.count.setText(tr("{v0} en curso", v0=active) if active else "")
        self.cancel_all.setVisible(active > 0)
        self.clear_done.setVisible(n - active > 0)

    def open_result(self, did) -> None:
        d = self.manager.items.get(did)
        if d and d.state == linkdl.DONE and d.files:
            self.open_file.emit(d.files[0])

    def reveal_result(self, did) -> None:
        d = self.manager.items.get(did)
        if d and d.files:
            tools.reveal_in_explorer(d.files[0])

    # ------------------------------------------------------------------ eventos
    def showEvent(self, e):
        super().showEvent(e)
        if not self._engine_checked and self._install_state is None:
            self.check_engine()
        # El portapapeles solo se lee al pulsar «Pegar»: leerlo al mostrar la página lo haría sin pedirlo y, en
        # Windows, la lectura puede atender otros eventos en mitad de la presentación de la ventana.

    def dragEnterEvent(self, e):
        md = e.mimeData()
        if linkdl.extract_urls(md.text() if md.hasText() else " ".join(u.toString() for u in md.urls())):
            e.acceptProposedAction()

    def dropEvent(self, e):
        md = e.mimeData()
        urls = linkdl.extract_urls(md.text() if md.hasText() else " ".join(u.toString() for u in md.urls()))
        if urls:
            self.url.setText("\n".join(urls) if len(urls) > 1 else urls[0])
            e.acceptProposedAction()

    def shutdown(self) -> None:
        if self._install_state is not None:
            self._install_state["cancel"] = True
        self.manager.shutdown()

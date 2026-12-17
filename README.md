# AERO Player 2.0.0 Alpha 3 · Windows x64

David Seva Gonzalvez (ElTal74) · GPL-3.0-or-later

Aplicación de escritorio en Rust 2024, con iced y wgpu. Esta edición de desarrollo está en español de España. No envía telemetría ni muestra publicidad.

[Web oficial](https://eltal74.github.io/AeroPlayer/) · [English announcement](RELEASE.md) · [Descargas de la alfa](https://github.com/ElTal74/AeroPlayer/releases/tag/v2.0.0-alpha.3) · [Versión estable 1.5.0](https://github.com/ElTal74/AeroPlayer/releases/tag/v1.5.0)

![AERO Player en Ónix](website/0-home.png)

## Elegir una descarga

| Archivo | Uso |
| --- | --- |
| [setup.exe](https://github.com/ElTal74/AeroPlayer/releases/download/v2.0.0-alpha.3/setup.exe) | Instalar para tu cuenta de Windows |
| [AERO-Player.exe](https://github.com/ElTal74/AeroPlayer/releases/download/v2.0.0-alpha.3/AERO-Player.exe) | Abrir directamente y guardar ajustes en tu perfil |
| [AERO-Windows-x64.zip](https://github.com/ElTal74/AeroPlayer/releases/download/v2.0.0-alpha.3/AERO-Windows-x64.zip) | Usar la versión portable |
| [SHA256SUMS.txt](https://github.com/ElTal74/AeroPlayer/releases/download/v2.0.0-alpha.3/SHA256SUMS.txt) | Verificar las descargas |

La reescritura se instala en una carpeta independiente y guarda los datos por separado. La versión anterior se conserva en [legacy/1.x](https://github.com/ElTal74/AeroPlayer/tree/legacy/1.x).

## Primer uso

1. Descomprime el ZIP en una carpeta con permiso de escritura. Mantén juntos `AERO Player.exe` y `portable.flag`. Para abrir la descarga directa basta con ejecutar `AERO-Player.exe`.
2. Pulsa sobre una portada de **Sesiones AERO** para escuchar un instrumental incluido. Pulsa el icono de onda de la barra inferior para ver su espectro. Los seis temas se sintetizan localmente. La colección se puede ocultar en Ajustes › General.
3. Pulsa **Añadir carpeta** para indexar música y vídeo o arrastra un archivo a la ventana. Quitar una carpeta de la biblioteca conserva sus archivos. La rueda del ratón acerca la imagen en el visor.
4. Cambia entre Ónix, Liquid Glass y Fluent en Ajustes › Apariencia. Liquid Glass permite graduar la opacidad. Las esquinas de la ventana normal usan un radio sutil. Haz clic en el símbolo A de la esquina superior izquierda para plegar o desplegar el menú. El color personalizado acepta seis dígitos hexadecimales. Los ajustes se guardan al salir.
5. Arrastra varios archivos al **Conversor**, elige el formato y revisa la carpeta de destino. Para recortar un vídeo escribe el inicio y final en segundos. La parte decimal usa punto. **Tareas** permite cancelar la cola y reintentar el último error.

**Instalación opcional.** El ejecutable llamado `setup.exe` abre el asistente de carpeta, estilo y variante. Es el mismo binario que el reproductor. La instalación crea `AERO Player.exe`, `aero-theme.json` y `AERO-LICENSE.txt` en la carpeta elegida. No registra accesos directos, asociaciones ni servicios. Si ya hay ajustes guardados se respetan. Para quitar la instalación, cierra la aplicación y retira esos tres archivos de la carpeta de instalación. El instalador y el reproductor usan el mismo binario y tienen el mismo hash. La firma de la descarga se indica en la publicación de GitHub. Si falta una firma de confianza, Windows puede advertir sobre el editor. Comprueba el origen de la descarga y el hash sin desactivar las protecciones de Windows.

**Datos locales.** En modo portable se guardan en la subcarpeta `AeroPlayer-data`. La instalación usa `%APPDATA%\AeroPlayer\v2`. Se almacenan preferencias, rutas de biblioteca, registros de tareas y, cuando se edita texto, el último borrador recuperable desde Crear. Desactivar Historial impide añadir archivos recientes. La posición de los vídeos y el historial de tareas tienen controles separados.

## Atajos

| Teclas | Función |
| --- | --- |
| Ctrl + O | Abrir archivo |
| Ctrl + K | Búsqueda global |
| Espacio | Reproducir o pausar |
| Flechas izquierda y derecha | Pista anterior o siguiente |
| F11 | Alternar pantalla completa |
| Esc | Volver o salir de pantalla completa |
| Esc o Espacio en Vista rápida | Cerrar la vista |

## Qué incluye

- Audio con Rodio sobre Symphonia y CPAL, cola, favoritos, listas locales e importación y exportación M3U8. Se muestran las letras de un fichero LRC con el mismo nombre que la canción. Los dos modos de espectro usan FFT de las muestras.
- Vídeo con FFmpeg y ffprobe externos. Se decodifica en procesos aparte y se dibuja en una textura dentro de la ventana. La presentación está limitada a 960 × 540 y 30 fps. Para subtítulos coloca un archivo SRT en UTF-8 junto al vídeo, con el mismo nombre base. El temporizador pausa la reproducción a los 30 minutos.
- Biblioteca SQLite con índice FTS5, escaneo de carpetas, filtros sin acentos y ordenación en memoria. Explorador de carpetas añadidas. El acceso a Vista rápida funciona dentro de AERO.
- Visor de imágenes y edición en memoria con giro, reflejo, recorte cuadrado, brillo, blanco y negro y exportación PNG. Paint admite pincel, borrador blanco, líneas, rectángulos y deshacer.
- Textos UTF-8 y extracción de texto de DOCX, ODT y PPTX. El editor guarda TXT o Markdown. Las hojas se editan como CSV de la primera pestaña y se pueden guardar en XLSX. Las fórmulas compatibles se trasladan cuando el lector las proporciona. Revisa las fórmulas antes de abrir un libro exportado en una suite ofimática. El formato, las imágenes y las pestañas adicionales no se conservan.
- Conversión local por lotes de imágenes y medios. ZIP con opción AES-256 y TAR.GZ. Extracción en carpeta nueva de ZIP, TAR y TAR.GZ, con límites de 8 GiB y 25 000 entradas. Se rechazan rutas no seguras, enlaces simbólicos y colisiones en la extracción.
- En **Descargas**, pulsa **Preparar descargas** en Windows x64 para instalar o actualizar yt-dlp. AERO instala también Deno, FFmpeg y ffprobe si faltan. Comprueba el SHA-256 publicado en GitHub para cada paquete oficial antes de guardarlo en la subcarpeta `tools` de los datos de AERO. Las instalaciones del sistema se conservan. Se necesita internet y hasta 300 MB de descarga para una instalación nueva.
- Pega uno o varios enlaces públicos separados por espacios y elige una resolución preferida para MP4, MKV o WebM, o extrae MP3, M4A, FLAC, WAV, OGG u Opus. AERO procesa un elemento por enlace y guarda el resultado en la carpeta de destino. Solo para contenido propio o autorizado. La compatibilidad depende de la página, el contenido y el motor. No se importan sesiones del navegador. La aplicación no desbloquea vídeos privados ni contenido protegido por DRM. Si un enlace devuelve un error de acceso, comprueba los permisos y actualiza el motor.

## Límites de la alfa

Todavía faltan BitTorrent, PDF y OCR, HEIC y AVIF, edición ofimática con maquetación y presentaciones, editor de vídeo multipista, capas y herramientas avanzadas de Paint, edición de etiquetas, formatos de archivo adicionales como RAR y 7Z, imágenes de disco, Mica en Fluent, teclas multimedia globales, atajos configurables, integración con el Explorador, bandeja, instancia única, actualizaciones verificadas y desinstalador integrado. El tema Liquid Glass usa un fondo translúcido, reflejos y refracción del fondo de la aplicación. En Windows 11 con efectos de transparencia activos y composición compatible, solicita el desenfoque nativo del escritorio. La intensidad del fondo depende de Windows y de la GPU. Los objetivos de rendimiento y la accesibilidad completa por teclado están pendientes. La aplicación no está traducida a los demás idiomas del encargo.

GitHub Pages sirve la carpeta `website/`. Las pruebas opcionales de descarga se documentan en `tests/download.rs`. La verificación de CI se ejecuta en Windows, Linux y macOS. El paquete público de esta alfa es para Windows x64. La rama 1.x conserva la última distribución estable para Linux y macOS.

## Compilación y verificación

Con Rust estable y las herramientas nativas del sistema, ejecuta desde la raíz del proyecto los comandos siguientes.

```text
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
cargo run --release -- --review --gallery
cargo run --release -- --review --bench --long
```

La opción `--at=x,y` fija la posición inicial en coordenadas lógicas.

En Linux hacen falta las cabeceras de ALSA, Wayland y XKB. Las capturas y mediciones de prueba se escriben en `.review`. El indicador de redibujado mide eventos de ventana. No representa fotogramas de vídeo ni garantiza una frecuencia sostenida. La prueba audiovisual genera un clip sintético con FFmpeg cuando está disponible.

En Windows, `./packaging/windows.ps1` crea las descargas en `dist/windows`. Para una publicación estable se exige una identidad de firma Authenticode de confianza y un sello de tiempo. Nunca guardes certificados ni claves privadas en el repositorio.

La matriz de pruebas de imágenes cubre siete formatos de entrada, cinco de salida y nueve combinaciones de tamaño y color. El resto de pruebas cubre funciones seleccionadas de reproducción, documentos, seguridad de escritura, instalador y archivos comprimidos. No equivalen a una certificación de todas las funciones.

La copia de iced_wgpu 0.14.0 en `vendor/` conserva la licencia MIT original. La adaptación de `src/window/compositor.rs` da prioridad a DirectComposition en Windows y permite recurrir al renderizador predeterminado si no se puede inicializar DirectX 12.

Las ilustraciones de las sesiones y la fotografía de cabecera se generaron con ImageGen. Los prompts están en `assets/README.md`. El símbolo de AERO y los iconos de los controles están dibujados en el código.

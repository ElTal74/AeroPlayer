# AERO Player 2.0.0 Alpha 11 · Windows, Linux y macOS

David Seva Gonzalvez (ElTal74) · GPL-3.0-or-later

Aplicación de escritorio en Rust 2024, con iced, tiny-skia y wgpu. Esta edición de desarrollo está en español de España. No envía telemetría ni muestra publicidad.

[Web oficial](https://eltal74.github.io/AeroPlayer/) · [English announcement](RELEASE.md) · [Descargas de la alfa](https://github.com/ElTal74/AeroPlayer/releases/tag/v2.0.0-alpha.11) · [Versión estable 1.5.0](https://github.com/ElTal74/AeroPlayer/releases/tag/v1.5.0)

![AERO Player en Ónix](website/0-home.png)

## Recuperación y limpieza

- En **Recuperación › Papelera** pulsa **Ver papelera**. Ordena por fecha de eliminación o por tamaño, busca por nombre o ruta y selecciona los elementos. Puedes restaurarlos en su carpeta original, elegir otra o eliminarlos definitivamente. Si la carpeta original ya no existe, elige otra. La eliminación definitiva no garantiza el borrado físico de los datos.
- Si la Papelera ya se vació, reduce las escrituras en el disco y abre AERO como administrador en Windows. En **Recuperación › Análisis NTFS**, escribe la letra de una unidad NTFS local. AERO lee sus registros eliminados con su propio motor, sin instalar otras herramientas. Ordena por fecha de modificación y guarda los resultados en otra unidad. Un nombre recuperado no garantiza que se conserve el contenido. Comprueba los archivos antes de usarlos.
- Esta primera versión admite datos residentes y archivos normales con extensiones de datos completas en un único registro. Omite registros dañados o reutilizados, archivos comprimidos, dispersos o cifrados con EFS y bloques marcados en uso. El análisis puede ser parcial si el índice está muy fragmentado o si alcanza 20 000 resultados. La Papelera admite hasta 50 000 elementos por consulta.
- **Limpieza** permite examinar temporales, volcados de errores y cachés de DirectX, Chrome y Edge del perfil predeterminado en Windows. En otros sistemas se buscan miniaturas de la caché del usuario. Elige 7, 30 o 90 días. Revisa las rutas y selecciona categorías, páginas o archivos antes de confirmar. Un análisis se limita a 100 000 entradas o 25 000 candidatos. Las cachés pueden volver a generarse.
- **Liberar RAM de AERO** descarta cachés del reproductor. En Windows solicita además una reducción de su memoria residente y muestra la medida antes y después. El ahorro puede ser temporal. Las demás aplicaciones siguen abiertas.

## Otras funciones

- En **Biblioteca › Álbumes**, haz clic derecho y elige **Ocultar álbum**. Para recuperarlo entra en **Ocultos**, haz clic derecho y pulsa **Mostrar álbum**. La visibilidad es independiente de los datos editados y los archivos originales se conservan.
- En el menú clásico del Explorador de Windows, **Comprimir con AERO…** y **Extraer con AERO…** abren una ventana compacta. Elige el nombre, la carpeta y las opciones antes de empezar. En Windows 11 puede ser necesario pulsar **Mostrar más opciones**. El conversor y el visor ofrecen las mismas opciones.
- En **Ajustes › General** puedes elegir el formato predeterminado del Explorador y el cierre automático al terminar correctamente. **Ajustes › Multimedia** permite personalizar el tamaño de las portadas, el formato de descarga, el temporizador y el salto de reproducción con Mayús y las flechas izquierda y derecha.
- En **Descargas**, pega un enlace de una lista pública de YouTube y elige **Ver lista** para seleccionar vídeos con permiso de descarga. Cuando la fuente proporciona una miniatura compatible, AERO intenta incorporarla al audio.

## Elegir una descarga

| Archivo | Uso |
| --- | --- |
| [setup.exe](https://github.com/ElTal74/AeroPlayer/releases/download/v2.0.0-alpha.11/setup.exe) | Instalar para tu cuenta de Windows |
| [AERO-Player.exe](https://github.com/ElTal74/AeroPlayer/releases/download/v2.0.0-alpha.11/AERO-Player.exe) | Abrir directamente y guardar ajustes en tu perfil |
| [AERO-Windows-x64.zip](https://github.com/ElTal74/AeroPlayer/releases/download/v2.0.0-alpha.11/AERO-Windows-x64.zip) | Usar la versión portable |
| [AERO-Linux-x64.tar.gz](https://github.com/ElTal74/AeroPlayer/releases/download/v2.0.0-alpha.11/AERO-Linux-x64.tar.gz) | Linux x64, compilado en Ubuntu 24.04 |
| [AERO-macOS-arm64.zip](https://github.com/ElTal74/AeroPlayer/releases/download/v2.0.0-alpha.11/AERO-macOS-arm64.zip) | macOS con Apple silicon |
| [SHA256SUMS-all.txt](https://github.com/ElTal74/AeroPlayer/releases/download/v2.0.0-alpha.11/SHA256SUMS-all.txt) | Verificar las descargas |

La reescritura se instala en una carpeta independiente y guarda los datos por separado. La versión anterior se conserva en [legacy/1.x](https://github.com/ElTal74/AeroPlayer/tree/legacy/1.x).

## Primer uso

**Linux y macOS.** En Linux, descomprime el paquete y ejecuta `AERO-Player/aero-player` en una sesión gráfica. En una instalación mínima de Ubuntu con X11 necesitas también `libxkbcommon-x11-0` y ALSA. En macOS, descomprime el ZIP para obtener `AERO Player.app`. Esta alfa tiene firma local y carece de notarización de Apple. Gatekeeper puede impedir su apertura. En ambos sistemas instala FFmpeg y ffprobe para vídeo y conversión, y añade yt-dlp y Deno para las descargas. Los programas deben estar en el `PATH` disponible para AERO. Las actualizaciones en estos sistemas son manuales.

1. En Windows, descomprime el ZIP en una carpeta con permiso de escritura. Mantén juntos `AERO Player.exe` y `portable.flag`. Para abrir la descarga directa basta con ejecutar `AERO-Player.exe`.
2. Pulsa sobre una portada de **Sesiones AERO** para escuchar un instrumental incluido. Pulsa el icono de onda de la barra inferior para ver su espectro. Los seis temas se sintetizan localmente. La colección se puede ocultar en Ajustes › General.
3. Pulsa **Añadir carpeta** para indexar música y vídeo o arrastra un archivo a la ventana. Quitar una carpeta de la biblioteca conserva sus archivos. La rueda del ratón acerca la imagen en el visor.
4. Cambia entre Ónix, Liquid Glass y Fluent en Ajustes › Apariencia. Liquid Glass permite graduar la opacidad. Las esquinas de la ventana normal usan un radio sutil. Haz clic en el símbolo A de la esquina superior izquierda para plegar o desplegar el menú. El color personalizado acepta seis dígitos hexadecimales. Los ajustes se guardan al salir.
5. Arrastra varios archivos al **Conversor**, elige el formato y revisa la carpeta de destino. Para recortar un vídeo escribe el inicio y final en segundos. La parte decimal usa punto. **Tareas** permite cancelar la cola y reintentar el último error.

**Instalación para Windows.** Abre `setup.exe` y elige carpeta y estilo. Al actualizar una instalación compatible de AERO 2 se conservan los datos y el tema. El instalador comprueba el registro de Aplicaciones instaladas, añade un acceso en Inicio y permite crear otro en el escritorio. «Actualizar o reparar» conserva la biblioteca. También permite elegir la integración con «Abrir con», el menú contextual y la vista rápida al iniciar sesión. Windows conserva las aplicaciones predeterminadas. Las asociaciones y el asistente de Vista rápida se pueden quitar en Ajustes › Sistema › Aplicar al Explorador. El desinstalador en Aplicaciones instaladas conserva tus preferencias y archivos.

**Actualizaciones.** Una instalación de AERO 2 consulta las publicaciones de GitHub al abrir la aplicación, como máximo una vez cada doce horas tras una comprobación correcta. Las versiones alfa aceptan versiones alfa más recientes y estables de la misma versión mayor. Las estables solo aceptan estables. El reproductor comprueba el SHA-256 indicado en la API de GitHub, sustituye el ejecutable y usa la nueva versión en el próximo inicio. Puedes desactivar esta función o comprobar ahora desde Ajustes › Sistema. La versión portable y la descarga directa se actualizan manualmente. El hash comprueba la integridad del archivo. Esta alfa carece de firma Authenticode y Windows puede advertir sobre el editor. No desactives la protección de Windows.

**Álbumes.** En Biblioteca, abre Álbumes para ver las portadas. Selecciona una para ver sus pistas o reproducir el álbum. La búsqueda por canción muestra su álbum completo. Se usan las imágenes incrustadas y las portadas locales como `cover.jpg` o `folder.png`. En una biblioteca importada de la Alpha 4, pulsa «Volver a escanear» una vez para leer el artista de álbum y los números de disco y pista. Las canciones sin etiqueta de álbum se agrupan por carpeta.

**Inicio y consumo.** Cambia el saludo, la fecha, los accesos, los recientes, las sesiones y el panel del equipo desde Ajustes › General. En Apariencia, las ondas de luz usan el color del tema y pueden ocultarse. Equilibrado usa tiny-skia en Windows, Ahorro reduce la frecuencia del espectro y GPU solicita wgpu al reiniciar. Puedes probarlo también con `--gpu`. Las [mediciones locales](https://eltal74.github.io/AeroPlayer/benchmark.txt) describen las condiciones del ensayo.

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
- Biblioteca SQLite con índice FTS5, escaneo de carpetas, filtros sin acentos y ordenación en memoria. Explorador de carpetas añadidas. La opción del instalador registra un pequeño asistente de Vista rápida para el Explorador de Windows. Selecciona un archivo en la lista de una ventana del Explorador y pulsa Espacio o Ctrl + Mayús + Espacio. Las flechas recorren los archivos compatibles de la misma carpeta por orden alfabético. La ventana independiente conserva la sesión del reproductor.
- Visor de imágenes y edición en memoria con giro, reflejo, recorte cuadrado, brillo, blanco y negro y exportación PNG. Paint admite pincel, borrador blanco, líneas, rectángulos y deshacer.
- Textos UTF-8 y extracción de texto de DOCX, ODT y PPTX. El editor guarda TXT o Markdown. Las hojas se editan como CSV de la primera pestaña y se pueden guardar en XLSX. Las fórmulas compatibles se trasladan cuando el lector las proporciona. Revisa las fórmulas antes de abrir un libro exportado en una suite ofimática. El formato, las imágenes y las pestañas adicionales no se conservan.
- En Windows se pueden leer páginas PDF y guardar una página como PNG. El reconocimiento de texto de la página o imagen original depende del OCR y los idiomas instalados en Windows. Revisa el texto aproximado antes de guardarlo. HEIC y AVIF requieren los códecs de Windows.
- Conversión local de imágenes y medios. Crea ZIP y 7Z con AES-256 opcional, TAR.GZ y TAR.XZ. Explora y extrae ZIP, RAR, 7Z, TAR, GZ, XZ, TAR.GZ, TAR.XZ, CAB e ISO 9660/Joliet en carpeta nueva, con límites de 8 GiB de salida y 25 000 entradas. Para extraer solo un archivo o carpeta, introduce su ruta interna. No se sobrescribe una carpeta existente. No se admite toda variante de RAR, un archivo multivolumen ni todas las imágenes de disco.
- Abre un archivo .torrent v1 para consultar su índice local. Elige el destino y opcionalmente los números de archivo. Solo «Iniciar descarga» conecta con rastreadores y pares, que podrán ver tu IP. Utiliza contenido autorizado. Sin DHT, escucha, reenvío de puertos ni descubrimiento de red local. Necesita un rastreador operativo y pares accesibles. Pausa y reanuda la descarga en Tareas durante la sesión. Desactiva BitTorrent en Ajustes › Sistema.
- En **Descargas**, pulsa **Preparar descargas** en Windows x64 para instalar o actualizar yt-dlp. AERO instala también Deno, FFmpeg y ffprobe si faltan. Comprueba el SHA-256 publicado en GitHub para cada paquete oficial antes de guardarlo en la subcarpeta `tools` de los datos de AERO. Las instalaciones del sistema se conservan. Se necesita internet y hasta 300 MB de descarga para una instalación nueva.
- Pega uno o varios enlaces públicos separados por espacios y elige una resolución preferida para MP4, MKV o WebM, o extrae MP3, M4A, FLAC, WAV, OGG u Opus. AERO procesa los enlaces individuales o los elementos seleccionados en una lista y guarda el resultado en la carpeta de destino. Solo para contenido propio o autorizado. La compatibilidad depende de la página, el contenido y el motor. No se importan sesiones del navegador. La aplicación no desbloquea vídeos privados ni contenido protegido por DRM. Si un enlace devuelve un error de acceso, comprueba los permisos y actualiza el motor.

## Límites de la alfa

Siguen pendientes las suites completas de edición ofimática, de imagen y de vídeo multipista, OCR con reconstrucción de maquetación, búsqueda y miniaturas PDF, gestión avanzada de etiquetas, edición de archivos comprimidos existentes, creación de RAR, montaje de discos, controles multimedia globales, atajos configurables, bandeja, instancia única y las demás traducciones. Algunas acciones del menú contextual admiten un único archivo. Se puede usar la cola de la aplicación para procesar varios. La interfaz y las integraciones siguen en pruebas. El tema Liquid Glass usa un fondo translúcido, reflejos sutiles y el fondo real de Windows cuando el sistema lo permite. En Windows 11 con efectos de transparencia activos y composición compatible, solicita el desenfoque nativo del escritorio. La intensidad del fondo depende de Windows y de la GPU. Los objetivos de rendimiento y la accesibilidad completa por teclado están pendientes. La aplicación no está traducida a los demás idiomas del encargo.

GitHub Pages sirve la carpeta `website/`. Las pruebas opcionales de descarga se documentan en `tests/download.rs`. La verificación de CI se ejecuta en Windows, Linux y macOS. Al finalizar una publicación, `.github/scripts/pages.mjs` comprueba la lista de paquetes de GitHub y actualiza los enlaces de los siete idiomas al generar la web. Los paquetes para Linux x64 y macOS con Apple silicon se generan desde la misma etiqueta que los ejecutables de Windows. La rama 1.x conserva la distribución estable.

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

El renderizador iced_tiny_skia de vendor conserva la licencia MIT. La adaptación recorta las imágenes y concentra el dibujo en las regiones que cambian. Las ondas de la cabecera se calculan durante la compilación. Las portadas de las sesiones se generaron con ImageGen. Los prompts están en `assets/README.md`. El símbolo de AERO y los iconos de los controles están dibujados en el código.

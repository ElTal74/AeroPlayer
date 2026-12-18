# AERO Player 2 · Alpha 9

Right-click an album to play it, change its title, artist or artwork, or hide it from Albums. You can restore the original details or bring a hidden album back from **Ocultos**. Edits stay in your local library and preserve your music files.

New audio downloads use the source video's thumbnail when available. AERO embeds the artwork in MP3, M4A, FLAC, WAV, Ogg Vorbis and Opus downloads. If the file cannot carry the picture, AERO tries to save a companion JPEG.

## Previous improvements

Windows file properties now use the same release number as the app and the installer registry entry.

Choose individual videos or select a whole public YouTube playlist before downloading. Paste one playlist URL in Downloads, choose View playlist and select the videos you have permission to save.

Seeking now retains the timeline scale. Quick preview has compact controls. Open a photo with Edit or send a video frame to Paint. Explorer now includes ZIP compression for folders and extraction commands for supported extensions in the classic context menu.

Settings adds optional transparency for Onyx and System, muted previews, paused playback on open, timer visibility and a partial English interface.

Liquid Glass now lets the desktop show through the entire window on supported Windows systems. Adjust the glass opacity in **Ajustes › Apariencia**. The sidebar, playback controls and welcome panel share the same blurred backdrop. Photos, album covers and video keep their original contrast.

The Albums tab now shows your collection as a grid of covers. Open an album to browse its tracks or start playback from any song. AERO looks for embedded artwork and local cover files. Artwork loads in the background, one page at a time.

## What's changed

- **Interface** · Fixed disappearing icons when moving the pointer across the sidebar and controls. The regression test compares partial redraws with full frames at 100%, 125%, 150% and 200% scaling.
- **Home** · Drive letters now sit next to their storage bars.
- **Windows setup** · The installer is a separate executable. Setup checks the Installed apps entry, creates a Start menu shortcut and offers a desktop shortcut. Choose **Actualizar o reparar** to repair an existing installation without losing your settings.
- **Library** · Album artist, disc and track tags determine grouping and playback order. Rescan an older library once to refresh these tags.

Spanish is the default language. Use **setup.exe** on Windows for Explorer integration and automatic updates. **AERO-Player.exe** runs directly. The portable ZIP keeps settings in its own folder.

[Download AERO Player](https://eltal74.github.io/AeroPlayer/en.html) · [Test notes](https://eltal74.github.io/AeroPlayer/benchmark.txt)

## Linux and macOS

- **AERO-Linux-x64.tar.gz** was built on Ubuntu 24.04. Extract the folder and run `aero-player` from a graphical session. Minimal X11 installations require `libxkbcommon-x11-0`.
- **AERO-macOS-arm64.zip** contains an Apple silicon app bundle. This preview has an ad hoc signature and has not been notarized by Apple. Gatekeeper may prevent it from opening.
- **SHA256SUMS-all.txt** lists all five packages. Explorer integration, the installer, automatic updates and Windows PDF and OCR support are specific to Windows. Install FFmpeg and ffprobe separately on Linux and macOS for video playback.

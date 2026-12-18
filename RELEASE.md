# AERO Player 2 · Alpha 4

On Windows, select a file in File Explorer and press **Space**. AERO opens a separate preview, so you can check a photo, read a PDF or listen to a track without replacing the queue in your player. Use the arrow keys to browse nearby files and press Space or Escape to close.

This release brings a quieter Home screen with a graphite wave pattern, a custom greeting and controls for each section. The Windows renderer now redraws smaller regions, generates the included music as it plays and stores only changed pixels in Paint’s undo history.

## Inside this release

- **Windows integration** adds optional Open with entries, context commands, a Start menu shortcut and a per-user uninstaller.
- **Archives** include ZIP and 7Z creation with optional AES-256, TAR.GZ and TAR.XZ creation, and extraction from RAR, CAB and ISO 9660 images. Select a path to extract just one file or folder.
- **Documents** gain page-by-page PDF viewing and text recognition using available Windows OCR languages.
- **BitTorrent** lets you inspect a local torrent before connecting. Choose what to download and pause or resume during the session. Your IP address becomes visible to peers and trackers during transfer. Only download content you have permission to use.
- **Windows installations** can check GitHub for updates, verify the release asset against GitHub’s SHA-256 digest and use the new build on the next launch. You can turn this off in Settings.

[Download AERO Player](https://eltal74.github.io/AeroPlayer/en.html) · [Read the test notes](https://eltal74.github.io/AeroPlayer/benchmark.txt)

The interface is in Spanish. On Windows x64, choose **setup.exe** for Explorer integration. The standalone executable and portable ZIP remain available for manual updates. The previous stable release is still available on GitHub.

## Linux and macOS

- **AERO-Linux-x64.tar.gz** was built on Ubuntu 24.04. Extract the folder and run `aero-player` from a graphical session. Minimal X11 installations require `libxkbcommon-x11-0`.
- **AERO-macOS-arm64.zip** contains an Apple silicon app bundle. This preview has an ad hoc signature and has not been notarized by Apple. Gatekeeper may prevent it from opening.
- **SHA256SUMS-all.txt** lists all five packages. Explorer integration, the installer, automatic updates and Windows PDF and OCR support are specific to Windows. Install FFmpeg and ffprobe separately on Linux and macOS for video playback.

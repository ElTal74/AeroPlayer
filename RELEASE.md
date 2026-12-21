# AERO Player 2 · Alpha 11

**Recovery and Cleanup are now part of AERO Player.**

On Windows, browse the Recycle Bin by date, size or original path. Restore selected files, choose another folder or confirm permanent deletion. For files that have already left the bin, AERO includes a read-only NTFS scanner. Run as administrator for this scan and save recovered files to a different drive. No external recovery software is needed. A surviving file record does not guarantee intact contents. Overwritten data and unsupported file layouts may be unrecoverable.

**Cleanup** lets you review older temporary files, crash dumps and selected Windows caches by age and size. Nothing is selected by default. Choose individual files or entire categories before confirming removal. The memory tool releases AERO caches and shows how the player's working set changes on Windows. The effect can be temporary.

Both tools run on demand. AERO keeps results in memory until you close the results or quit. Windows builds in this alpha are unsigned.

## Archives and albums

Create or extract an archive from Windows Explorer in a compact window. Choose a name and destination, protect ZIP or 7Z files with a password and follow progress without opening the full player. Empty folders are preserved in ZIP, 7Z, TAR.GZ and TAR.XZ.

Right-click an album and choose **Ocultar álbum** to hide it. Open **Ocultos** and choose **Mostrar álbum** to bring it back. Your tracks, artwork and edits stay intact.

## Playback and library

- Set cover size, sleep timer, download format and the Shift + Arrow seek interval in **Ajustes › Multimedia**.
- Choose the default Explorer archive format and automatic close behavior in **Ajustes › General**.
- Disable task history in **Ajustes › Privacidad**.
- Turning off resume now prevents old playback positions from being applied.
- Cancelling a library scan leaves the download queue running. Standalone archive windows skip library scans and system monitoring.

Spanish is the default language. Use **setup.exe** on Windows for Explorer integration and automatic updates. **AERO-Player.exe** runs directly. The portable ZIP keeps settings in its own folder.

[Download AERO Player](https://eltal74.github.io/AeroPlayer/en.html) · [Test notes](https://eltal74.github.io/AeroPlayer/benchmark.txt)

## Linux and macOS

- **AERO-Linux-x64.tar.gz** was built on Ubuntu 24.04. Extract the folder and run `aero-player` from a graphical session. Minimal X11 installations require `libxkbcommon-x11-0`.
- **AERO-macOS-arm64.zip** contains an Apple silicon app bundle. This preview has an ad hoc signature and has not been notarized by Apple. Gatekeeper may prevent it from opening.
- **SHA256SUMS-all.txt** lists all five packages. Explorer integration, the installer, automatic updates and Windows PDF and OCR support are specific to Windows. Install FFmpeg and ffprobe separately on Linux and macOS for video playback.

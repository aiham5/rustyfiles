# rustyfiles on Linux

This branch builds and runs rustyfiles on Linux (X11 and Wayland, through GPUI's own Linux backend).
It is a port in progress: browsing and the everyday file work are real, many Windows-only extras are switched off.

## Build on Arch / CachyOS

```sh
sudo pacman -S --needed base-devel rustup clang cmake pkgconf \
    libxkbcommon libxkbcommon-x11 wayland libxcb vulkan-icd-loader vulkan-headers \
    alsa-lib dbus fontconfig freetype2 zstd openssl
# a Vulkan driver for your GPU, one of:
sudo pacman -S --needed vulkan-radeon      # AMD
sudo pacman -S --needed vulkan-intel       # Intel
sudo pacman -S --needed nvidia-utils       # NVIDIA
# optional: copy/paste files with other file managers
sudo pacman -S --needed wl-clipboard xclip

rustup default stable
git clone -b linux https://github.com/aiham5/rustyfiles
cd rustyfiles
cargo build --release -p rf-app
./target/release/rustyfiles            # or: ./target/release/rustyfiles ~/Documents
```

The first release build takes a while (the workspace is large). Check only one package at a time
(`cargo check -p rf-app`): a few workspace members are Windows-only, so `cargo check --workspace` fails.

On Debian / Ubuntu the same packages are `libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-xcb-dev
libxcb1-dev libvulkan-dev libasound2-dev libdbus-1-dev libzstd-dev libssl-dev pkg-config clang cmake`.

## What works

Clicked through on a virtual screen: opening folders, the picture preview, Delete to the trash, Ctrl+C / Ctrl+V into
another folder, the drive list. The rest below is wired up and unit-tested but not clicked through yet.

- Browsing, tabs, breadcrumbs, sorting, tags, settings, the preview pane and picture previews
- Copy, move, rename, delete and paste, with conflict questions, progress, pause and cancel (`crates/rf-linux/src/engine.rs`)
- Trash: files go to the freedesktop trash (`~/.local/share/Trash`, or `.Trash-$UID` on other drives), so Dolphin,
  Nautilus and the desktop see them; the Recycle Bin page lists, restores and empties it (`crates/rf-linux/src/trash.rs`)
- Copy and paste of files: between rustyfiles windows always, and with other apps through `wl-copy`/`wl-paste`
  (Wayland) or `xclip` (X11) when installed
- Drives: read from `/proc/self/mountinfo` (`/`, `/home`, `/run/media/*`, `/media/*`, `/mnt/*`, network mounts),
  with labels, free space and removable/optical detection
- Opening files with the default app (`xdg-open`), "Open terminal here" (your Settings terminal, `$TERMINAL`,
  or konsole, gnome-terminal, kgx, xfce4-terminal, alacritty, kitty, foot, wezterm, ghostty, xterm)
- Archives, SFTP, picture conversion, the interface language from `LANG`

## Not on Linux yet (stubbed or hidden)

- Windows shell parts: the Dock and taskbar replacement, desktop, HyperGlass, "default file manager", Explorer catching,
  start with Windows, Windows registry features, the administrator helper
- Video playback and video thumbnails, audio/video conversion, SVG and PDF rendering, OCR, the snipping tool
- File-type icons from the system theme (generic icons are shown), disk usage and duplicate finder, eject,
  drag-out to other apps, file hashing from the preview pane
- Auto-update (Velopack) does nothing on Linux; update by pulling and rebuilding

## Tests

```sh
cargo test -p rf-linux      # Linux layer: file engine, trash, clipboard, image code
cargo test -p rf-app --lib  # most pass; tests written around C:\ and \\server paths fail on Linux
```

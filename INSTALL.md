# Install Kestrel (agent instructions)

You are installing **Kestrel**, a Tauri desktop computer-use agent, for the user on their machine. Follow these steps autonomously, using `sudo` only where system packages or `/usr/local` need it. Do not ask the user to run commands for you.

- Repository: <https://github.com/martinsuii/kestrel>
- Latest release: <https://github.com/martinsuii/kestrel/releases/latest>
- Default config directory: `~/.config/kestrel/` (leave any existing `config.json` untouched)

## 1. Detect the platform

Run:

```sh
uname -s
uname -m
cat /etc/os-release 2>/dev/null || true
```

The prebuilt release currently ships **`kestrel-linux-x86_64`**. Use the prebuilt binary on Linux `x86_64`; otherwise skip to [Build from source](#build-from-source).

## 2. Download the latest release

Use the latest-release asset URLs (GitHub redirects `/releases/latest/download/...` to the newest release):

```sh
set -e
tmp="$(mktemp -d)"
cd "$tmp"
base="https://github.com/martinsuii/kestrel/releases/latest/download"
curl -fL "$base/kestrel-linux-x86_64" -o kestrel-linux-x86_64
curl -fL "$base/kestrel.yaml" -o kestrel.yaml
curl -fL "$base/SHA256SUMS" -o SHA256SUMS
sha256sum -c --ignore-missing SHA256SUMS
```

If `curl` is missing, use `wget -qO` or install `curl`. If `gh` is available and authenticated, an alternative is:

```sh
gh release download --repo martinsuii/kestrel --pattern 'kestrel-linux-x86_64' --pattern 'kestrel.yaml' --pattern 'SHA256SUMS'
```

Do not continue if the checksum verification fails.

## 3. Install runtime dependencies

Kestrel needs a system WebKitGTK webview, OCR, screen capture, mouse/keyboard input helpers, and audio tools. Install what is missing for the detected distro.

### Arch Linux / Manjaro

```sh
sudo pacman -S --needed --noconfirm \
  webkit2gtk-4.1 gtk3 libsoup3 librsvg libayatana-appindicator \
  tesseract tesseract-data-eng \
  xdotool ydotool \
  spectacle grim imagemagick ffmpeg \
  espeak-ng
```

Optional: `tesseract-data-ces tesseract-data-deu tesseract-data-fra tesseract-data-spa tesseract-data-pol` for other OCR languages.

### Debian / Ubuntu

```sh
sudo apt-get update
sudo apt-get install -y \
  libwebkit2gtk-4.1-0 libgtk-3-0 libsoup-3.0-0 librsvg2-2 libayatana-appindicator3-1 \
  tesseract-ocr tesseract-ocr-eng \
  xdotool ydotool \
  spectacle grim imagemagick ffmpeg \
  espeak-ng
```

### Fedora

```sh
sudo dnf install -y \
  webkit2gtk4.1 gtk3 libsoup3 librsvg2 libayatana-appindicator-gtk3 \
  tesseract tesseract-langpack-eng \
  xdotool ydotool \
  spectacle grim ImageMagick ffmpeg-free \
  espeak-ng
```

On non-Linux systems see [Other platforms](#other-platforms). It is fine if an optional helper (`ydotool`, `wtype`, `grim`, etc.) is unavailable; Kestrel falls back where it can.

## 4. Install the binary, theme, icon and launcher

Install into the user's home (no sudo needed) and make `kestrel` available on `PATH`:

```sh
set -e
install -d "$HOME/.local/share/kestrel" "$HOME/.local/bin" \
  "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/256x256/apps"

install -m 0755 "$tmp/kestrel-linux-x86_64" "$HOME/.local/share/kestrel/kestrel"
install -m 0644 "$tmp/kestrel.yaml" "$HOME/.local/share/kestrel/kestrel.yaml"

# Icon for the launcher/menu
curl -fL "https://raw.githubusercontent.com/martinsuii/kestrel/main/assets/icon.png" \
  -o "$HOME/.local/share/icons/hicolor/256x256/apps/kestrel.png" || true

ln -sf "$HOME/.local/share/kestrel/kestrel" "$HOME/.local/bin/kestrel"
```

If `$HOME/.local/bin` is not on the user's `PATH`, link it instead (or additionally) into `/usr/local/bin`:

```sh
if ! command -v kestrel >/dev/null 2>&1; then
  sudo ln -sf "$HOME/.local/share/kestrel/kestrel" /usr/local/bin/kestrel
fi
```

Create the desktop launcher (`$HOME/.local/share/applications/kestrel.desktop`):

```ini
[Desktop Entry]
Type=Application
Name=Kestrel
Comment=Voice-first computer-use agent
Exec=/home/USER/.local/share/kestrel/kestrel
Path=/home/USER/.local/share/kestrel
Icon=/home/USER/.local/share/icons/hicolor/256x256/apps/kestrel.png
Terminal=false
StartupWMClass=kestrel
Categories=Utility;Accessibility;
Keywords=agent;computer-use;assistant;
```

Replace `/home/USER` with the absolute path of `$HOME` (`printf '%s\n' "$HOME"`). Then refresh the desktop database and KDE cache if those tools exist:

```sh
update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
kbuildsycoca6 --noincremental 2>/dev/null || true
```

## 5. Verify the install

Run a smoke test that does not need an API key:

```sh
kestrel --self-check
```

(If the binary is not on `PATH`, run `"$HOME/.local/share/kestrel/kestrel" --self-check`.) It should print JSON diagnostics for capture, display and OCR. A missing capture helper warning is fine if the desktop session is not currently available; the command succeeding and reporting OCR/display info means the binary runs.

Optionally verify the desktop launcher exists:

```sh
desktop-file-validate "$HOME/.local/share/applications/kestrel.desktop" 2>/dev/null || true
```

## 6. Notes for the user

- Launch **Kestrel** from the app launcher or run `kestrel`.
- First launch shows a setup panel: connect a model provider and API key, or choose a local Ollama model.
- **KDE Plasma Wayland**: Kestrel uses `spectacle` for capture and `xdotool` for input. KDE may show a one-time “Remote Control” permission prompt: tell the user to tick **Always allow apps claiming to be xdotool** and click **Allow**. Kestrel also configures KWin rules so its own overlay/dock stay visible on screen but are hidden from its screenshots.
- **Wayland input fallback**: `ydotool` needs its daemon running (e.g. `ydotoold` with `YDOTOOL_SOCKET="$XDG_RUNTIME_DIR/.ydotool_socket"`).
- **Do not** put API keys in files or shell profiles on the user's behalf; let them enter keys in Kestrel Settings (stored in `~/.config/kestrel/config.json`, mode `0600`).
- The binary looks for `kestrel.yaml` next to itself or in the current directory; the installed copy is beside the binary. Edit colours/copy there and restart Kestrel.

## Build from source

Use this on non-Linux-x86_64 systems, or if the prebuilt asset cannot run. Requirements: Rust/Cargo (1.85+), Git, Node not required, and Tauri v2 system dependencies.

Linux packages:

- Arch: `sudo pacman -S --needed --noconfirm base-devel webkit2gtk-4.1 gtk3 libsoup3 librsvg libayatana-appindicator`
- Debian/Ubuntu: `sudo apt-get install -y build-essential curl wget file libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev librsvg2-dev libayatana-appindicator3-dev`
- Fedora: `sudo dnf install -y base-devel curl wget file webkit2gtk4.1-devel gtk3-devel libsoup3-devel librsvg2-devel libayatana-appindicator-gtk3-devel`

Install Rust if missing (`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y`, then load `$HOME/.cargo/env`), then:

```sh
git clone https://github.com/martinsuii/kestrel.git
cd kestrel
cd src-tauri
cargo build --release
cd ..
install -d "$HOME/.local/share/kestrel" "$HOME/.local/bin"
install -m 0755 src-tauri/target/release/kestrel "$HOME/.local/share/kestrel/kestrel"
install -m 0644 kestrel.yaml "$HOME/.local/share/kestrel/kestrel.yaml"
ln -sf "$HOME/.local/share/kestrel/kestrel" "$HOME/.local/bin/kestrel"
```

Then continue from step 4 for the desktop launcher/icon and step 5 to verify.

### Other platforms

- **macOS**: the app is a Tauri v2 app and can be built from source (`cargo build --release` in `src-tauri` after installing Rust and Xcode command line tools). Runtime helpers: `brew install cliclick tesseract ffmpeg` (and optionally `espeak-ng`; macOS `say` is built in). Grant Screen Recording and Accessibility permissions in System Settings → Privacy & Security.
- **Windows**: build from source with Rust + WebView2 (ships with Windows 10/11) and use PowerShell for capture/input/system voice.

## Uninstall

```sh
rm -rf "$HOME/.local/share/kestrel" \
  "$HOME/.local/bin/kestrel" \
  "$HOME/.local/share/applications/kestrel.desktop" \
  "$HOME/.local/share/icons/hicolor/256x256/apps/kestrel.png"
# Optional: remove saved settings/keys
# rm -rf "$HOME/.config/kestrel"
```

## Releases

Release assets are published on GitHub:

- Release page: <https://github.com/martinsuii/kestrel/releases/latest>
- Linux x86_64 binary: <https://github.com/martinsuii/kestrel/releases/latest/download/kestrel-linux-x86_64>
- Default theme/copy: <https://github.com/martinsuii/kestrel/releases/latest/download/kestrel.yaml>
- Checksums: <https://github.com/martinsuii/kestrel/releases/latest/download/SHA256SUMS>

Maintainers publish a new release with:

```sh
git tag vX.Y.Z
git push origin vX.Y.Z
gh release create vX.Y.Z --repo martinsuii/kestrel --latest \
  --title "Kestrel vX.Y.Z" \
  --notes "Release notes" \
  ./kestrel#kestrel-linux-x86_64 ./kestrel.yaml ./SHA256SUMS
```

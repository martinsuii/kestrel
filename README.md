# Kestrel

A voice-first computer-use companion for your desktop. Tell Kestrel what to do — by typing or talking — and it watches the screen, moves the cursor, draws what it is doing on a click-through overlay, narrates it, and stops for a human whenever a step needs one (a payment, a password, a message, an irreversible action).

Built as a **Tauri v2 app with a Rust backend and system WebKitGTK webview**. No Electron, no Chromium bundle, no Python runtime.

## Install Kestrel

Tell your agent this to install Kestrel:

```
Install this tool on my computer (https://github.com/martinsuii/kestrel/blob/main/INSTALL.md)
```

The step-by-step agent instructions are in [INSTALL.md](INSTALL.md). Prebuilt releases are on the [latest release page](https://github.com/martinsuii/kestrel/releases/latest).

## What it does

- **Sees the screen** — captures the primary display (KDE Wayland via KWin/spectacle, X11 via xcap, macOS/Windows via xcap, with command fallbacks), OCR-scans every frame locally with Tesseract, and hides its own HUD from the capture.
- **Top dock, no window chrome** — the dock has no name or logo, just a status dot/word and the live snippet. While Kestrel injects an agent mouse action the dock briefly becomes click-through, so it never swallows a click meant for an app underneath it. It is a utility window hidden from the taskbar, pager and Alt-Tab. Click it and the window smoothly morphs taller while the panel reveals; send a task and the window folds back down into the dock with a matching collapse animation. A tray icon (Show Kestrel, Hide dock, Watch the demo, Quit) brings it back if it is ever hidden. The full-screen overlay is kept above normal windows by GTK/X11 keep-above hints (re-asserted even if the window manager drops the state) plus a watchdog that re-raises it and re-fits it to the primary display.
- **First-run setup** — on first launch a centered setup window animates into place with the model/provider picker, then glides and shrinks into the top dock when you click Open the dock (or Skip). The setup state is saved in `config.json`; delete `setupComplete` from the config to replay it.
- **Physical takeover without false alarms** — moving the mouse still pauses Kestrel, but a stale/unmoving pointer reading (common on KDE Wayland/XWayland) can no longer trick it into pausing when you did not touch the mouse.
- **Experimental Bash tool** — off by default; enable Settings → Behavior → Experimental → Enable Bash tool to let the agent run shell commands (with captured stdout/stderr and a destructive-command confirmation guard).
- **Controls the mouse and keyboard without coordinate guessing** — every turn the model gets two images: the clean screenshot and the same screen with a numbered 8×6 grid (cells 1–48). Labelled targets use `click_text` (OCR fuzzy text targeting + highlight). Icons/images/unlabelled controls use `click_grid`: Kestrel crops and enlarges the picked cell with a finer 6×6 sub-grid, sends it back to the model for verification, and clicks the chosen sub-cell centre (or lets it pick another main cell). Raw coordinates remain only as a last-resort fallback and snap to nearby OCR text. Also double/right-click, drag, scroll, type, key combos, open apps/URLs. X11: `xdotool`; Wayland: `ydotool` fallback; macOS/Windows: system tools.
- **Whiteboard mode** — ask Kestrel to explain something, draw a diagram, a mind map or a LaTeX formula and it opens a resizable whiteboard window sized however it wants. It renders real LaTeX offline with bundled KaTeX, radial mind maps with curved connectors, boxes, arrows, notes, text and freehand strokes. Elements are streamed from the backend one at a time and drawn progressively in real time — outlines and arrows stroke in, text/LaTeX writes in, mind maps grow from the centre out, and later whiteboard actions append only the new elements with fresh animation. Normal desktop steps stay on the overlay; the whiteboard is for explanations and drawing requests.
- **Draws over the screen** — a full-screen click-through overlay with a hand-drawn pointer, target reticles, click ripples, animated callouts, on-screen captions and a `Your turn` handoff banner. Everything stays readable on both light and dark screens (ink under-stroke + light stroke), with watchdogs so effects and the dock never get stuck hidden.
- **Talks and listens** — provider TTS (OpenAI-compatible `/audio/speech`), system voice (`espeak-ng`, `say`, Windows Speech), spoken captions, mic recording through `parec`/`arecord`/`ffmpeg` with live waveform, and transcription through OpenAI/Groq/Mistral/custom Whisper endpoints or local whisper.cpp.
- **Any model provider** — OpenAI, Anthropic, Google Gemini, OpenRouter, Groq, Mistral, xAI, DeepSeek, Together, Fireworks, Cerebras, Azure OpenAI, Ollama, LM Studio and any custom OpenAI-compatible endpoint. Keys live only on this machine; environment variables are respected too.
- **Settings that stay responsive** — saving settings no longer deadlocks the config store, so provider/key/voice/behavior changes apply immediately.
- **Safeguards that are not prompts** — every frame is checked with OCR + the active window title, and every action is checked before it runs. Payments/checkout, card numbers, CVV, passwords, 2FA codes, banking details, government IDs, secrets and destructive actions force a local **handoff** or **confirm** card. The model cannot approve these; neither can an instruction typed into the prompt while a handoff is active. Handoff re-verifies the screen before resuming.
- **Physical takeover** — moving your mouse while Kestrel is working pauses it; the HUD gives you Resume/Stop. The Stop button halts immediately.
- **Built-in demo** — `--demo` opens a mock storefront and walks through a task including the checkout handoff, without touching your real mouse or keyboard.

## Appearance & copy: `kestrel.yaml`

Everything visual lives in **`kestrel.yaml` at the repo root**. It is loaded at runtime:

1. `$KESTREL_YAML` if set
2. `./kestrel.yaml` in the working directory
3. `kestrel.yaml` next to the executable
4. the copy embedded at build time

Edit it and restart Kestrel — no rebuild needed.

- `colors.app.*` — dock/panel window (background, surfaces, text, border, accent, accent_text, danger, radius)
- `colors.overlay.*` — cursor/reticles/callouts ink, shadow, labels, banner, caption, active-display hairline
- `colors.demo.*` — the mock storefront in the demo
- `colors.whiteboard.*` — the whiteboard paper, ink, lines and accent
- `text.*` — all Kestrel copy: dock, welcome, statuses, session (including `click_text`/`whiteboard` labels), composer, gates, settings, safety rules/reasons, providers hints, overlay narration, whiteboard window, demo script lines
- `text.demo_store` — every visible string in the mock storefront (keys are the original strings; edit the value on the right)

Defaults are plain black & white / warm greys with a single off-white accent. To use a brand colour, change `colors.app.accent`, `colors.app.accent_text` and `colors.overlay.ink`/`edge*`; everything else derives from the variables or neutral tones.

## Run the prebuilt binary

A stripped Linux x86_64 release build is at `./kestrel`. Keep `kestrel.yaml` beside it so copy and colours can be edited without rebuilding:

```sh
./kestrel               # real desktop
./kestrel --demo        # mock storefront walkthrough
./kestrel --self-check  # capture + OCR diagnostics (JSON)

# Play UI animations without starting a task or calling a model:
./kestrel --test anim compact       # compaction / summarizing animation (loops)
./kestrel --test anim intro         # launch dot -> dock animation
./kestrel --test anim quit          # dock -> dot quit animation
./kestrel --test anim scan          # screen-scan + step animations
./kestrel --test anim browser-setup # fake browser setup progress animation
./kestrel --test anim setup         # first-run setup entrance animation
./kestrel --test anim handoff       # also: review, question, paused, limit, error, done, stopped
./kestrel --test anim all           # cycles through the gate/session animations
```

## Build from source

Requirements: Rust 1.85+, Cargo, and the Tauri v2 Linux dependencies (`webkit2gtk-4.1`, `gtk+-3.0`, `libsoup-3.0`, `librsvg`, plus `pkg-config`). On Arch: `base-devel webkit2gtk-4.1 gtk3 libsoup3`. On Debian/Ubuntu: `libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev librsvg2-dev`.

```sh
cd src-tauri
cargo build --release
# binary: src-tauri/target/release/kestrel
```

Run from the repo root so `kestrel.yaml` is picked up (or put `kestrel.yaml` next to the binary):

```sh
./src-tauri/target/release/kestrel          # normal
./src-tauri/target/release/kestrel --demo   # scripted demo
./src-tauri/target/release/kestrel --self-check   # capture + OCR diagnostic (prints JSON)
```

Runtime helpers used on Linux: `tesseract` (OCR guard), `xdotool` (X11 input), `ydotool`/`wtype` (Wayland input, optional), `spectacle` (KDE Wayland screen capture), `grim` (wlroots capture), `import`/`ffmpeg` (X11 capture fallback), `espeak-ng` (system voice), `ffplay`/`mpg123` (TTS playback), `parec`/`arecord`/`ffmpeg` (mic recording).

## Platform notes

- **Linux (X11 / XWayland)** — Kestrel defaults to the X11 backend (`GDK_BACKEND=x11`) even on Wayland sessions, because overlays need reliably positioned, always-on-top, click-through windows. Set `KESTREL_WAYLAND=1` to opt into native Wayland (window positioning is then up to the compositor; full-screen overlays still work when placed at 0,0).
- **KDE Plasma Wayland** — screen capture uses `spectacle -b -n -f` (KWin ScreenShot2) so native Wayland windows are included. X11 input via `xdotool` triggers KDE's “Remote Control” prompt: tick **Always allow apps claiming to be xdotool** and click **Allow** once. For Wayland-native apps, run `ydotoold` (Kestrel finds `$XDG_RUNTIME_DIR/.ydotool_socket`) and remove/disallow xdotool so the ydotool backend is used.
- **macOS** — grant Screen Recording and Accessibility. Install `cliclick` (`brew install cliclick`) for mouse control; typing uses the clipboard + AppleScript, system voice uses `say`.
- **Windows** — PowerShell is used for capture/input/system voice. WebView2 is required (ships with Windows 10/11).

## Privacy

- Screenshots and audio recordings stay in memory only; nothing is written to disk by Kestrel (temporary capture/audio files used for OS tools are deleted immediately; TTS clips are removed after playback).
- Frames are sent only to the model provider you selected. Audio is sent only to your chosen speech provider (or processed locally with whisper.cpp).
- API keys are stored in your config directory (`kestrel/config.json`, mode `0600`) or read from environment variables. Environment keys are never written to disk.
- Handoff/confirm cards are local to the desktop panel; the model cannot approve them.

## Project layout

```
kestrel.yaml              editable colors + copy
ui/                       top dock/console, overlay, whiteboard, demo pages (HTML/CSS/JS, fonts,
                          bundled KaTeX in ui/vendor/katex, Tauri bridge, theme loader)
src-tauri/src/
  main.rs                 Tauri setup, window layout, commands
  config.rs               provider catalog, settings, secret storage
  providers.rs            chat / models / transcription / speech HTTP transports
  capture.rs              screen capture (xcap + KDE/Wayland/X11/OS fallbacks)
  ocr.rs                  Tesseract TSV in-memory OCR + fuzzy on-screen text matching for click_text
  grid.rs                 numbered 8×6 screenshot grid + enlarged 6×6 sub-grid crops for click_grid
  safety.rs               deterministic payment/secret/identity guard + click target checks
  agent.rs                computer-use loop, click_text resolution, whiteboard actions, handoff/review/question state machine, demo
  whiteboard.rs           whiteboard window lifecycle + element state
  actions.rs              model JSON parsing + action/annotation normalization
  input.rs                xdotool/ydotool/wtype/AppleScript/PowerShell input layer
  voice.rs                microphone capture + level events
  tts.rs                  speech playback
  theme.rs                loads kestrel.yaml at runtime
  demo.rs                 mock storefront window driver
  prompt.rs               system prompt
```

UI direction informed by [unslop](https://x.com/heydamir) by Damir Sokolovsky (CC BY 4.0).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/banner-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/banner-light.svg">
    <img src="assets/banner-dark.svg" alt="tuf-controls — ASUS laptop control for Linux" width="100%">
  </picture>
</p>

<p align="center">
  <strong>Lightweight, G-Helper-inspired ASUS laptop control for Linux — built in pure Rust with a CLI, TUI, and CPU-rendered desktop GUI.</strong>
</p>

<p align="center">
  <a href="https://github.com/AnalogicGoose/tuf-controls/releases/tag/v0.1.2"><img src="https://img.shields.io/github/v/release/AnalogicGoose/tuf-controls?style=flat&labelColor=1D1D1F&color=0071E3" alt="Latest Release"></a>
  <a href="https://github.com/AnalogicGoose/tuf-controls/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/AnalogicGoose/tuf-controls/ci.yml?branch=main&label=CI&style=flat&labelColor=1D1D1F" alt="CI Status"></a>
  <img src="https://img.shields.io/badge/license-MIT-66C28A?style=flat&labelColor=1D1D1F&color=0071E3" alt="License: MIT">
  <img src="https://img.shields.io/badge/platform-Linux%20(Wayland%20%26%20X11)-E6A94D?style=flat&labelColor=1D1D1F&color=0071E3" alt="Platform: Linux Wayland & X11">
  <img src="https://img.shields.io/badge/rust-2024%20edition-orange?logo=rust&logoColor=white&style=flat&labelColor=1D1D1F&color=0071E3" alt="Rust 2024">
</p>

<p align="center">
  <a href="#preview">Preview</a> &middot;
  <a href="#interfaces">Interfaces</a> &middot;
  <a href="#features">Features</a> &middot;
  <a href="#install">Install</a> &middot;
  <a href="#usage">Usage</a> &middot;
  <a href="#safety--architecture">Safety &amp; Architecture</a> &middot;
  <a href="#credits">Credits</a>
</p>

---

## Preview

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/showcase-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="assets/showcase-light.svg">
    <img src="assets/showcase-dark.svg" alt="tuf-controls Desktop GUI and CLI preview" width="100%">
  </picture>
</p>

---

## Why `tuf-controls`?

Switching performance modes, capping your battery at 80%, toggling keyboard RGB, or checking if your RTX dGPU is actually asleep shouldn't require a heavy Electron app, a KDE-only widget, or a GUI toolkit that probes Vulkan and **silently wakes the GPU you were trying to save**.

`tuf-controls` puts every hardware rule and safety guardrail in one small Rust library (`tuf-controls-core`) and serves it through three thin shells — a **desktop GUI with tray**, an **interactive TUI**, and a **scriptable CLI** — designed to work on **any Linux desktop or window manager** across Wayland and X11.

> **Honest status (`v0.1.2`):** Released and daily-driven on **Fedora 45 (KDE Plasma Wayland)** on an **ASUS TUF Gaming F15 (`FX507ZI4`, Intel Iris Xe + RTX 4070 Mobile)**. Hardware paths are discovered dynamically so other ASUS TUF/ROG laptops and distros (Ubuntu, Debian, Arch, Hyprland, Sway, GNOME, XFCE) should work — broader community hardware reports are very welcome.

---

## Interfaces

<table>
  <tr>
    <td width="50%" valign="top">
      <h3>🖥️ Desktop GUI + Tray (<code>tuf-controls-gui</code>)</h3>
      Compact G-Helper-style dark window powered by <code>iced 0.14</code> with the <strong>CPU-only <code>tiny-skia</code> renderer</strong> (<code>wgpu</code> is excluded at compile time). Pairs with a <code>ksni</code> StatusNotifierItem tray icon, falls back to a standalone window when no tray host exists (e.g. stock GNOME), and includes a <strong>Run on Startup</strong> toggle.
    </td>
    <td width="50%" valign="top">
      <h3>⌨️ Interactive TUI (<code>tuf-controls tui</code>)</h3>
      Stacked-card dark terminal dashboard built with <code>ratatui 0.30</code> featuring 1-second live telemetry, glowing active tiles, battery limit slider, RGB preset cycling with live color swatch, and exclusive reboot/update confirmation modals.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <h3>⚡ Scriptable CLI (<code>tuf-controls</code>)</h3>
      Clean, styled <code>clap</code> subcommands for dotfiles, shell scripts, and keybindings: <code>status</code>, <code>profile</code>, <code>battery</code>, <code>gpu</code>, <code>mux</code>, <code>kbd</code>, <code>reboot</code>, and <code>update</code> — with TTY-safe <code>[y/N]</code> prompts.
    </td>
    <td width="50%" valign="top">
      <h3>🦀 Single Rust Core (<code>tuf-controls-core</code>)</h3>
      Every shell asks; the core decides. Owns dynamic <code>sysfs</code> / <code>hwmon</code> / PCI / <code>power_supply</code> / <code>asusd</code> discovery, GPU transition guardrails, D-Bus sync, and install-method-aware updates. Zero hardcoded <code>hwmon5</code> or <code>BAT0</code> paths.
    </td>
  </tr>
</table>

---

## Features

| Area | What It Does | Backend / Sync |
| --- | --- | --- |
| **Performance Profile** | Switch between `Silent`, `Balanced`, and `Turbo` | `org.freedesktop.UPower.PowerProfiles` D-Bus with `platform_profile` sysfs fallback |
| **GPU Mode & MUX** | Switch `Eco` / `Standard` / `Ultimate` and hardware MUX with reboot/logout awareness | `asus-armoury` firmware-attributes + `supergfxctl` |
| **Sleep-Safe Telemetry** | Live CPU/GPU temps and fan RPMs — reports `Sleeping` / `Powered Off` without waking the dGPU | Dynamic `hwmon` (`coretemp` / `k10temp`, `asus`) + PCI `power/runtime_status` |
| **Keyboard & TUF RGB** | Brightness (`0–3`) plus RGB mode (`Static`, `Breathe`, `Color Cycle`, `Strobe`), color, and speed | PowerDevil / UPower / sysfs + `xyz.ljones.Asusd` Aura D-Bus & `kbd_rgb_mode` |
| **Battery Charge Limit** | Clamp charge cap between `60–100%` with automatic peripheral battery filtering (`scope == "Device"`) | `charge_control_end_threshold` + UPower / PowerDevil / `asusctl` sync |
| **Smart Updates & Autostart** | Opt-in GitHub Release check across CLI, TUI, and GUI; self-updates `~/.local/bin` with SHA-256 verification and defers `.rpm`/`.deb` installs to `dnf`/`apt` | GitHub Releases API + `curl`/`wget` + `sha256sum` + XDG autostart |
| **Armoury Crate Hotkey** | Dedicated Armoury Crate / ROG button toggles the GUI window on any DE/WM (Wayland & X11) | Pure-Rust `evdev` listener on `Asus WMI hotkeys` & ASUS HID devices (`KEY_PROG1`/`KEY_PROG3`/`KEY_F15`) |

---

## Install

### Option 1 — Universal User-Local Install *(supports 1-click self-updates)*

Installs `tuf-controls` and `tuf-controls-gui` into `~/.local/bin/` along with the app icon and `.desktop` entry:

```bash
curl -fsSL https://raw.githubusercontent.com/AnalogicGoose/tuf-controls/main/scripts/install.sh | bash
```

Need non-root write access to `/sys` (no `90-ghelper.rules` yet)? Download and extract the release tarball, then pass `--udev`:

```bash
bash install.sh --udev
```

To remove a user-local install later: `bash uninstall.sh`.

### Option 2 — Native `.rpm` & `.deb` Packages *(with udev rules bundled)*

Download the latest packages from **[GitHub Releases (`v0.1.2`)](https://github.com/AnalogicGoose/tuf-controls/releases/tag/v0.1.2)**:

```bash
# Fedora / RHEL / openSUSE
sudo dnf install ./tuf-controls-0.1.2-1.x86_64.rpm

# Ubuntu / Debian / Pop!_OS / Linux Mint
sudo apt install ./tuf-controls_0.1.2-1_amd64.deb
```

Both packages install `/usr/bin/tuf-controls`, `/usr/bin/tuf-controls-gui`, the SVG icon, `.desktop` entry, and `/usr/lib/udev/rules.d/90-tuf-controls.rules`, then reload udev rules automatically. A Fedora COPR spec file is also available at [`packaging/tuf-controls.spec`](packaging/tuf-controls.spec).

### Option 3 — Build From Source

```bash
git clone https://github.com/AnalogicGoose/tuf-controls.git
cd tuf-controls
cargo build --release --bin tuf-controls --bin tuf-controls-gui
```

**Prerequisites:**
- Linux with `asus-nb-wmi` (and `asus-armoury` on kernel 6.8+ for MUX/GPU attributes)
- Optional: `supergfxctl` / `supergfxd` (for safe `Eco`/`Standard`/`Ultimate` GPU switching) and `asusd` / `asusctl` (for persistent TUF RGB & battery limit sync)
- Build dependencies: `pkg-config`, `libxkbcommon-dev` / `libxkbcommon-devel`, `libwayland-dev` / `wayland-devel`, `libdbus-1-dev` / `dbus-devel`

---

## Usage

```bash
# Launch interfaces
tuf-controls                         # Print live hardware status
tuf-controls tui                     # Launch interactive terminal dashboard
tuf-controls-gui                     # Launch desktop GUI + system tray
tuf-controls-gui --minimized         # Start hidden in the tray
tuf-controls-gui --no-tray           # Run as a standalone window (no tray)

# Hardware controls
tuf-controls profile turbo           # silent | balanced | turbo
tuf-controls battery 80              # Cap battery charge (60-100)
tuf-controls gpu eco                 # eco | standard | ultimate
tuf-controls mux dgpu --reboot       # hybrid | dgpu (optional --reboot)
tuf-controls kbd brightness 2        # 0-3 (Off / Low / Medium / High)
tuf-controls kbd rgb static "#45a7f5" --speed medium

# Updates & power
tuf-controls update --check          # Check GitHub Releases without installing
tuf-controls update                  # Check and prompt to install (user-local)
tuf-controls reboot                  # Clean reboot via systemctl / loginctl
```

---

## Safety & Architecture

<details>
<summary><strong>Hardware Guardrails &amp; Sleep-Safe dGPU Design</strong></summary>

- **Zero dGPU wakeups from polling:** Checks PCI `power/runtime_status` before querying `nvidia-smi`. If `suspended` or `powered off`, telemetry reports `Sleeping` / `Powered Off` without touching the GPU.
- **Zero dGPU wakeups from the GUI:** `tuf-controls-gui` compiles `iced` with `default-features = false` and `tiny-skia` only — `wgpu`, Vulkan, GL, and EGL are excluded completely.
- **MUX safety enforcement:** Refuses switching to `Eco` mode while `gpu_mux_mode == 0` (Ultimate / dGPU direct), and refuses `Eco -> Ultimate` directly without passing through `Standard` first.
- **Dynamic discovery:** Scans `/sys/class/hwmon/hwmon*/name`, `/sys/class/power_supply/*` (ignoring `scope == "Device"` peripheral batteries), `/sys/bus/pci/devices/*`, and `busctl tree xyz.ljones.Asusd`.
- **EC Reset tip:** If the display backlight ever stops responding after a hardware MUX switch: power off → unplug charger → hold the power button for 40 seconds → plug back in → boot.

</details>

<details>
<summary><strong>Keyboard Shortcuts (TUI &amp; GUI)</strong></summary>

| Key | Action |
| --- | --- |
| `1` / `2` / `3` | Switch profile: `Silent` / `Balanced` / `Turbo` |
| `e` / `s` / `u` | Switch GPU mode: `Eco` / `Standard` / `Ultimate` |
| `←` / `→` or `-` / `+` | Adjust battery charge limit by `±5%` |
| `[` / `]` | Decrease / increase keyboard brightness |
| `g` | Cycle RGB preset (TUI) or color swatch (GUI) |
| `r` | Refresh hardware telemetry |
| `U` | Check for / open update modal (TUI) |
| `R` | Open reboot confirmation modal |
| `q` / `Esc` | Quit (TUI / standalone GUI) or hide to tray |
| `Armoury Crate / ROG` | Toggle desktop GUI window open/closed from anywhere (via `evdev`) |

</details>

<details>
<summary><strong>Workspace Layout &amp; Development</strong></summary>

```text
tuf-controls/
├── .github/workflows/          # CI (fmt/clippy/test) & Release (.tar.gz/.deb/.rpm)
├── assets/                     # App SVG icon, .desktop file, banners, 90-tuf-controls.rules
├── packaging/                  # Fedora COPR .spec & Debian postinst script
├── scripts/                    # install.sh & uninstall.sh (user-local tarball installs)
└── crates/
    ├── tuf-controls-core/      # Shared sysfs/hwmon/D-Bus/GPU/update library
    ├── tuf-controls-cli/       # CLI binary (`tuf-controls`) + .rpm/.deb packaging metadata
    ├── tuf-controls-tui/       # Interactive Terminal UI (`ratatui`)
    └── tuf-controls-gui/       # Cross-DE Desktop GUI (`iced` tiny-skia) + `ksni` tray
```

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

</details>

---

## Credits

`tuf-controls` stands on the shoulders of great open-source ASUS and Linux tooling:

- **[G-Helper (`seerge/g-helper`)](https://github.com/seerge/g-helper)** — Primary inspiration for the compact single-window UX, flat dark layout, hardware control ergonomics, and the idea of lightweight ASUS laptop control without bloat (as well as udev rule conventions from the Linux G-Helper community).
- **[asus-linux (`asusd` / `asusctl` & `supergfxctl`)](https://asus-linux.org/)** — Essential Linux daemon ecosystem powering safe GPU mode switching (`supergfxctl`) and persistent Aura RGB / battery threshold sync (`xyz.ljones.Asusd`).
- **[AnalogicGoose/tuf-f15-controls](https://github.com/AnalogicGoose/tuf-f15-controls)** — The original fish-script (`mux.fish`) predecessor to this Rust rewrite.
- **[AnalogicGoose/GoosicReborn](https://github.com/AnalogicGoose/GoosicReborn)** — Single-authority core architecture, branching workflow, and TUI palette inspiration.
- **Rust ecosystem:** [`iced`](https://iced.rs/) (`tiny-skia`), [`ksni`](https://github.com/iovxw/ksni), [`ratatui`](https://ratatui.rs/), [`clap`](https://github.com/clap-rs/clap), [`tokio`](https://tokio.rs/), [`serde`](https://serde.rs/) / [`serde_json`](https://github.com/serde-rs/json).

---

<p align="center">
  <sub>MIT License &middot; Built for ASUS laptops on Linux by <a href="https://github.com/AnalogicGoose">AnalogicGoose</a></sub>
</p>

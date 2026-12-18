Name:           tuf-controls
Version:        0.1.2
Release:        1%{?dist}
Summary:        Minimalistic Linux hardware control for ASUS laptops (CLI, TUI, GUI)

License:        MIT
URL:            https://github.com/AnalogicGoose/tuf-controls
Source0:        %{url}/archive/v%{version}/%{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  pkg-config
BuildRequires:  libxkbcommon-devel
BuildRequires:  wayland-devel
BuildRequires:  dbus-devel

Requires:       udev

%description
DE-agnostic Linux control tool for ASUS laptops featuring a shared Rust core,
clap CLI, interactive ratatui TUI, and G-Helper-inspired iced desktop GUI with
StatusNotifierItem (ksni) tray support.

%prep
%autosetup

%build
cargo build --release --locked --bin tuf-controls --bin tuf-controls-gui

%install
install -Dm755 target/release/tuf-controls %{buildroot}%{_bindir}/tuf-controls
install -Dm755 target/release/tuf-controls-gui %{buildroot}%{_bindir}/tuf-controls-gui
install -Dm644 assets/tuf-controls.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/tuf-controls.svg
install -Dm644 assets/tuf-controls.desktop %{buildroot}%{_datadir}/applications/tuf-controls.desktop
install -Dm644 assets/90-tuf-controls.rules %{buildroot}%{_udevrulesdir}/90-tuf-controls.rules

%post
udevadm control --reload-rules >/dev/null 2>&1 || :
udevadm trigger --subsystem-match=power_supply --subsystem-match=leds --subsystem-match=firmware-attributes --subsystem-match=platform --subsystem-match=input >/dev/null 2>&1 || :
gtk-update-icon-cache -f -t %{_datadir}/icons/hicolor >/dev/null 2>&1 || :
update-desktop-database %{_datadir}/applications >/dev/null 2>&1 || :

%postun
if [ $1 -eq 0 ]; then
    udevadm control --reload-rules >/dev/null 2>&1 || :
    gtk-update-icon-cache -f -t %{_datadir}/icons/hicolor >/dev/null 2>&1 || :
    update-desktop-database %{_datadir}/applications >/dev/null 2>&1 || :
fi

%files
%{_bindir}/tuf-controls
%{_bindir}/tuf-controls-gui
%{_datadir}/icons/hicolor/scalable/apps/tuf-controls.svg
%{_datadir}/applications/tuf-controls.desktop
%{_udevrulesdir}/90-tuf-controls.rules

%changelog
* Fri Dec 18 2026 Bismarck Flores <bismarckf555@gmail.com> - 0.1.2-1
- Add DE-agnostic Armoury Crate / ROG hardware button listener to toggle the GUI window
- Add ASUS hotkey input rules to 90-tuf-controls.rules

* Fri Dec 18 2026 Bismarck Flores <bismarckf555@gmail.com> - 0.1.1-1
- Render exact banner SVG logo for window, XDG, and HiDPI tray icons via resvg
- Add public README and theme-aware SVG showcase assets

* Fri Dec 18 2026 Bismarck Flores <bismarckf555@gmail.com> - 0.1.0-1
- Initial release with CLI, TUI, iced desktop GUI, ksni tray, and udev rules

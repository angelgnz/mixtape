Name:           mixtape
Version:        0.1.0
Release:        1%{?dist}
Summary:        Music library synchronizer for Micro SD / DAP players with M3U/M3U8 playlists (CLI, TUI, GUI)

License:        MIT
URL:            https://github.com/angelgnz/mixtape
Source0:        https://github.com/angelgnz/mixtape/archive/refs/tags/v%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  pkgconfig(xkbcommon)
BuildRequires:  pkgconfig(wayland-client)
BuildRequires:  pkgconfig(x11)
BuildRequires:  pkgconfig(xcb)
BuildRequires:  pkgconfig(gl)

Requires:       rsync
Requires:       util-linux
Recommends:     gvfs-smb
Recommends:     udisks2
Recommends:     glib2

%description
Mixtape is a Rust music synchronizer for Micro SD cards and portable audio
players (DAPs), featuring SMB/local discovery, rsync transfer progress with
free-space checks, natural-sorted M3U/M3U8 playlist generation, library stats,
an interactive TUI (ratatui), and a native desktop GUI (eframe/egui).

%prep
%autosetup -n mixtape-%{version}

%build
cargo build --release --workspace --locked

%install
install -Dm755 target/release/mixtape %{buildroot}%{_bindir}/mixtape
install -Dm755 target/release/mixtape-gui %{buildroot}%{_bindir}/mixtape-gui

install -Dm644 contrib/mixtape-gui.desktop %{buildroot}%{_datadir}/applications/mixtape-gui.desktop
install -Dm644 contrib/mixtape.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/mixtape.svg

%files
%license LICENSE
%doc README.md
%{_bindir}/mixtape
%{_bindir}/mixtape-gui
%{_datadir}/applications/mixtape-gui.desktop
%{_datadir}/icons/hicolor/scalable/apps/mixtape.svg

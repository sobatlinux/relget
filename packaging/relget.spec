%global debug_package %{nil}

Name:           relget
Version:        0.1.0
Release:        1%{?dist}
Summary:        Track upstream GitHub releases and install Fedora RPMs
License:        MIT
URL:            https://github.com/sobatlinux/relget
Source0:        %{name}-%{version}.tar.gz
ExclusiveArch:  x86_64

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  make
BuildRequires:  gtk4-devel
BuildRequires:  libadwaita-devel

Requires:       dnf5
Requires:       rpm
Requires:       sudo

%description
Relget tracks upstream GitHub releases and installs or updates the matching
RPM through dnf5, while the system package manager keeps ownership of files
and dependencies.

This package contains the command-line interface.

%package gui
Summary:        GTK4 frontend for Relget
Requires:       dnf5
Requires:       rpm
Requires:       polkit
Requires:       gtk4
Requires:       libadwaita

%description gui
The native GTK4 and libadwaita frontend for Relget. It provides an adaptive
application list and detail view for adding, checking, installing, upgrading,
and removing tracked applications.

Privileged operations use the system polkit agent; Relget never prompts for or
stores a password.

%prep
%autosetup

%build
cargo build --release --locked

%install
rm -rf %{buildroot}
install -Dpm755 target/release/relget %{buildroot}%{_bindir}/relget
install -Dpm755 target/release/relget-gui %{buildroot}%{_bindir}/relget-gui
install -Dpm644 data/io.github.sobatlinux.Relget.desktop \
    %{buildroot}%{_datadir}/applications/io.github.sobatlinux.Relget.desktop
install -Dpm644 data/io.github.sobatlinux.Relget.svg \
    %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/io.github.sobatlinux.Relget.svg
install -Dpm644 data/io.github.sobatlinux.Relget.metainfo.xml \
    %{buildroot}%{_datadir}/metainfo/io.github.sobatlinux.Relget.metainfo.xml

%files
%license LICENSE
%doc README.md
%{_bindir}/relget

%files gui
%license LICENSE
%{_bindir}/relget-gui
%{_datadir}/applications/io.github.sobatlinux.Relget.desktop
%{_datadir}/icons/hicolor/scalable/apps/io.github.sobatlinux.Relget.svg
%{_datadir}/metainfo/io.github.sobatlinux.Relget.metainfo.xml

%changelog
* Mon Dec 07 2026 SobatLinux <sobatlinux@users.noreply.github.com> - 0.1.0-1
- Initial release.

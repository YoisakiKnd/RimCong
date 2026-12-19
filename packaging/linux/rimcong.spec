Name: rimcong
Version: %{app_version}
Release: 1%{?dist}
Summary: RimWorld mod manager with desktop, terminal and command line interfaces
License: MIT
ExclusiveArch: x86_64
Requires: gtk4 >= 4.14
%global debug_package %{nil}

%description
Manage local RimWorld installations, scan mods, check dependencies, sort and save profiles.

%install
mkdir -p %{buildroot}/usr/bin %{buildroot}/usr/share/{applications,icons/hicolor/scalable/apps,doc/rimcong}
install -m755 "%{bundle}/rimcong" "%{bundle}/rimcong-desktop" %{buildroot}/usr/bin/
install -m644 "%{bundle}/org.rimcong.desktop.desktop" %{buildroot}/usr/share/applications/
install -m644 "%{bundle}/org.rimcong.desktop.svg" %{buildroot}/usr/share/icons/hicolor/scalable/apps/
cp -r "%{bundle}/docs"/. %{buildroot}/usr/share/doc/rimcong/

%files
/usr/bin/rimcong
/usr/bin/rimcong-desktop
/usr/share/applications/org.rimcong.desktop.desktop
/usr/share/icons/hicolor/scalable/apps/org.rimcong.desktop.svg
/usr/share/doc/rimcong

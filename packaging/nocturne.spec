%global _build_id_links none
%global __os_install_post %{nil}
Name: nocturne
Version: %{app_version}
Release: 1
Summary: Local music player with animated ASCII visualizers
URL: https://github.com/wypiek/nocturne
License: Unspecified (application) and OFL-1.1 (fonts)
Requires: vulkan-loader
Requires: libwayland-client
Requires: fontconfig

%description
Nocturne plays a local music library with album artwork, a playlist,
three animated visualizers and optional Discord Rich Presence.

%install
mkdir -p "%{buildroot}"
cp -a "%{staged}/usr" "%{buildroot}/"

%files
/usr/bin/nocturne
/usr/share/applications/Nocturne.desktop
/usr/share/icons/hicolor/512x512/apps/Nocturne.png
/usr/share/doc/nocturne

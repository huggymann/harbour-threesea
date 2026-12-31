# SPDX-License-Identifier: AGPL-3.0-only
# Flavours (ADR 0004): Lite (Jolla Store rules) by default; `--with full` adds the background
# service at login and calls. `--with store` leaves out the GitHub update check (ADR 0014) for a
# store's build, which brings its own updates. `--with linked` builds Threesea D instead, a linked
# device of an ID whose main app runs elsewhere (ADR 0042): always the Full flavour, for GitHub only.
%bcond_with linked
%bcond_with full
%if %{with linked}
%global with_full 1
%define linked_config CONFIG+=linked
%else
%define linked_config %{nil}
%endif
%bcond_with store
# Emulator builds only (scripts/sdk-build.sh sets it for i486): the demo chats.
%bcond_with demo
%if %{with store}
%define store_config CONFIG+=store
%else
%define store_config %{nil}
%endif
%if %{with demo}
%define demo_config CONFIG+=demo
%else
%define demo_config %{nil}
%endif
%if %{with linked}
Name:       harbour-threesail-d
Summary:    Unofficial Threema client for Sailfish OS, a linked device
%else
Name:       harbour-threesail
Summary:    Unofficial Threema client for Sailfish OS
%endif
Version:    0.5.4
Release:    1
License:    AGPLv3
URL:        https://github.com/huggymann/threesail
Source0:    %{name}-%{version}.tar.bz2
Source1:    %{name}-rpmlintrc
Requires:   sailfishsilica-qt5 >= 0.10.9
# The database key lives in Sailfish Secrets; not every image ships the daemon (the 5.1 emulator
# does not).
Requires:   amber-qml-plugin-mpris
Requires:   sailfishsecretsdaemon
Requires:   sailfishsecretsdaemon-secretsplugins-default
BuildRequires:  pkgconfig(sailfishapp) >= 1.0.2
BuildRequires:  pkgconfig(Qt5Core)
BuildRequires:  pkgconfig(Qt5Qml)
BuildRequires:  pkgconfig(Qt5Quick)
BuildRequires:  pkgconfig(Qt5DBus)
BuildRequires:  pkgconfig(Qt5Multimedia)
BuildRequires:  pkgconfig(sailfishsecrets)
BuildRequires:  pkgconfig(nemonotifications-qt5)
BuildRequires:  pkgconfig(openssl)
BuildRequires:  desktop-file-utils
%if %{with full}
# Calls (ADR 0012): GStreamer's webrtcbin with libnice, DTLS/SRTP, SCTP, Opus and PulseAudio.
BuildRequires:  pkgconfig(gstreamer-1.0)
BuildRequires:  pkgconfig(gstreamer-sdp-1.0)
BuildRequires:  pkgconfig(gstreamer-webrtc-1.0)
BuildRequires:  pkgconfig(gstreamer-app-1.0)
BuildRequires:  pkgconfig(gstreamer-video-1.0)
BuildRequires:  pkgconfig(gstreamer-rtp-1.0)
BuildRequires:  pkgconfig(nice)
# The audio policy's call class, which opens the earpiece (ADR 0034).
BuildRequires:  pkgconfig(libresourceqt5)
# Echo cancellation: third_party/webrtc-audio-processing (BSD), built here and linked statically.
BuildRequires:  meson
BuildRequires:  ninja
BuildRequires:  pkgconfig(absl_base)
Requires:   gstreamer1.0-plugins-base
Requires:   gstreamer1.0-plugins-good
Requires:   gstreamer1.0-plugins-bad
Requires:   libnice
%endif

# Harbour: the only shared libraries of our own are the map renderer's, private under
# /usr/share/harbour-threesail/lib: nothing to provide, and nothing to require from elsewhere for them.
%define __provides_exclude_from ^%{_datadir}/.*$
%define __requires_exclude ^libQMapLibre.*$

%description
%if %{with linked}
Threesea D: a linked device of a Threema ID, like Threema for Desktop,
built on Threema's libthreema. Needs the ID's licensed main app
(Threema, or Threesea) on another device; it is set up by linking to it.
Not affiliated with or supported by Threema AG.
%else
Native Sailfish OS client for the Threema messenger, built on
Threema's libthreema. Requires a Threema Libre license from the
Threema Shop. Not affiliated with or supported by Threema AG.
%endif

%prep
%setup -q -n %{name}-%{version}

%build
# The Rust core is prebuilt by scripts/build-core.sh (see docs/build.md and
# docs/decisions/0002-rust-toolchain.md).
%ifarch aarch64
%define rust_triple aarch64-unknown-linux-gnu
%endif
%ifarch %{arm}
%define rust_triple armv7-unknown-linux-gnueabihf
%endif
%ifarch %{ix86}
%define rust_triple i686-unknown-linux-gnu
%endif
%if %{with full}
# On top of what rpm has exported (%%{optflags}: the optimisation and the target's CPU, which also
# selects SSE on i486 and NEON on armv7hl), for this command alone: %%qmake5 below takes $CXXFLAGS
# for the bridge.
CFLAGS="$CFLAGS -fstack-protector-strong -D_FORTIFY_SOURCE=2" \
CXXFLAGS="$CXXFLAGS -fstack-protector-strong -D_FORTIFY_SOURCE=2" \
meson setup target/wap-build third_party/webrtc-audio-processing --prefix=$PWD/target/wap \
    --libdir=lib --default-library=static --buildtype=release
meson install -C target/wap-build
%qmake5 RUST_TRIPLE=%{rust_triple} CONFIG+=full %{linked_config} %{store_config} %{demo_config} WAP_PREFIX=$PWD/target/wap
%else
%qmake5 RUST_TRIPLE=%{rust_triple} %{store_config} %{demo_config}
%endif
%make_build

%install
%qmake5_install
strip %{buildroot}%{_bindir}/%{name}
# The map renderer (scripts/maplibre/build.sh; MapLibre Native Qt, BSD-2-Clause, and the QML
# module MapboxMap, LGPL-3.0), private like Pure Maps' Jolla Store build: the QML module finds the
# library beside it through its RUNPATH. QtPositioning 5.3 is not a Harbour-allowed import; 5.4 is
# the same module on the device.
mkdir -p %{buildroot}%{_datadir}/%{name}/lib/qml
cp -a target/maplibre/libQMapLibre.so.3* %{buildroot}%{_datadir}/%{name}/lib/
cp -a target/maplibre/MapboxMap %{buildroot}%{_datadir}/%{name}/lib/qml/
sed -i 's/^import QtPositioning 5.3$/import QtPositioning 5.4/' \
    %{buildroot}%{_datadir}/%{name}/lib/qml/MapboxMap/MapboxMapGestureArea.qml
strip --strip-unneeded %{buildroot}%{_datadir}/%{name}/lib/libQMapLibre.so.3.* \
    %{buildroot}%{_datadir}/%{name}/lib/qml/MapboxMap/*.so
chmod 0644 %{buildroot}%{_datadir}/%{name}/lib/*.so* %{buildroot}%{_datadir}/%{name}/lib/qml/MapboxMap/*.so
%if %{with store}
# Asked once in builds for GitHub only; nothing opens it here (the core offers no update check).
rm %{buildroot}%{_datadir}/%{name}/qml/pages/UpdateCheckDialog.qml
%endif
%if %{with linked}
# The translations are named after the binary (SailfishApp loads <binary>-<language>.qm); the
# .ts files keep Threesea's names.
for f in %{buildroot}%{_datadir}/%{name}/translations/harbour-threesail*.qm; do
    b=${f##*/}
    mv "$f" "${f%%/*}/harbour-threesail-d${b#harbour-threesail}"
done
# A linked device's core refuses the main app's work: its pages stay out (rpm/main-app-pages.txt).
grep -v -e '^#' -e '^$' rpm/main-app-pages.txt | while read -r p; do
    rm %{buildroot}%{_datadir}/%{name}/qml/"$p"
done
%else
# Setting up by linking is Threesea D's alone.
rm %{buildroot}%{_datadir}/%{name}/qml/pages/LinkSetupPage.qml
%endif
desktop-file-install --delete-original --dir %{buildroot}%{_datadir}/applications \
    %{buildroot}%{_datadir}/applications/*.desktop
%if %{with full}
# The proximity sensor (voice messages at the ear): Sailjail's Sensors permission is not
# Harbour-allowed, so only the Full flavour asks for it; without it the feature stays off.
sed -i 's/^Permissions=.*/&;Sensors/' \
    %{buildroot}%{_datadir}/applications/%{name}.desktop
# Enabled for every user's session (the app itself does nothing if the user switched
# background running off).
mkdir -p %{buildroot}/usr/lib/systemd/user/post-user-session.target.wants
ln -s ../%{name}.service \
    %{buildroot}/usr/lib/systemd/user/post-user-session.target.wants/%{name}.service
%endif

%if %{with full}
# Lite has no scripts (Harbour restricts them): the app notices itself (bridge/applifecycle.h).
# Full keeps running in the background, so an update used to leave the old version running
# until the user turned that off, closed the app and reopened it. Stop the running instance
# (SIGTERM quits it cleanly) and start the new one in the background for each user who had
# it running; nobody else gets it started. Never fails the installation.
%posttrans
pids=""
uids=""
for proc in /proc/[0-9]*; do
    case "$(readlink "$proc/exe" 2>/dev/null)" in
        /usr/bin/%{name}|"/usr/bin/%{name} (deleted)")
            pids="$pids ${proc#/proc/}"
            uid=$(stat -c %u "$proc" 2>/dev/null) || continue
            case " $uids " in *" $uid "*) ;; *) uids="$uids $uid" ;; esac
            ;;
    esac
done
if [ -n "$pids" ]; then
    kill -TERM $pids 2>/dev/null || :
    for i in $(seq 1 30); do
        alive=""
        for pid in $pids; do [ -d "/proc/$pid" ] && alive="$alive $pid"; done
        [ -z "$alive" ] && break
        sleep 0.5
    done
    [ -n "$alive" ] && kill -KILL $alive 2>/dev/null || :
    for uid in $uids; do
        user=$(id -nu "$uid" 2>/dev/null) || continue
        bus=/run/user/$uid/dbus/user_bus_socket
        [ -S "$bus" ] || continue
        (runuser -u "$user" -- env XDG_RUNTIME_DIR=/run/user/$uid \
            DBUS_SESSION_BUS_ADDRESS=unix:path=$bus \
            /usr/bin/gdbus call --session --timeout 60 --dest org.threesail.%{name} \
            --object-path / --method org.threesail.harbourthreesail.background \
            >/dev/null 2>&1 &) || :
    done
fi
exit 0

# Removing the app stops it too.
%preun
if [ "$1" = 0 ]; then
    for proc in /proc/[0-9]*; do
        case "$(readlink "$proc/exe" 2>/dev/null)" in
            /usr/bin/%{name}|"/usr/bin/%{name} (deleted)")
                kill -TERM "${proc#/proc/}" 2>/dev/null || : ;;
        esac
    done
fi
exit 0
%endif

%files
%defattr(-,root,root,-)
%{_bindir}/%{name}
%{_datadir}/%{name}
%{_datadir}/applications/%{name}.desktop
%{_datadir}/icons/hicolor/*/apps/%{name}.png
%if %{with full}
/usr/lib/systemd/user/%{name}.service
%if %{with linked}
/usr/share/lipstick/notificationcategories/x-threesail-d.call.conf
%else
/usr/share/lipstick/notificationcategories/x-threesail.call.conf
%endif
/usr/lib/systemd/user/post-user-session.target.wants/%{name}.service
%endif

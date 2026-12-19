# SPDX-License-Identifier: GPL-3.0-only
# Flavours (ADR 0006): Lite (Jolla Store rules) by default; `--with full` adds Sailfish Secrets,
# the encrypted offline store and background playback. `--with store` leaves out the GitHub update
# check (ADR 0008) for a store's build, which brings its own updates.
%bcond_with full
%bcond_with store
%if %{with store}
%define store_config CONFIG+=store
%else
%define store_config %{nil}
%endif
Name:       harbour-spotime
Summary:    Unofficial Spotify client for Sailfish OS
Version:    0.1.0
Release:    1
License:    GPLv3
URL:        https://github.com/penttimus/harbour-spotime
Source0:    %{name}-%{version}.tar.bz2
Source1:    %{name}-rpmlintrc
Requires:   sailfishsilica-qt5 >= 0.10.9
BuildRequires:  pkgconfig(sailfishapp) >= 1.0.2
BuildRequires:  pkgconfig(Qt5Core)
BuildRequires:  pkgconfig(Qt5Qml)
BuildRequires:  pkgconfig(Qt5Quick)
BuildRequires:  pkgconfig(Qt5DBus)
BuildRequires:  pkgconfig(Qt5Multimedia)
BuildRequires:  desktop-file-utils
%if %{with full}
# The tokens and the offline store's key live in Sailfish Secrets (ADR 0005); not every image
# ships the daemon (the 5.1 emulator does not).
Requires:   sailfishsecretsdaemon
Requires:   sailfishsecretsdaemon-secretsplugins-default
BuildRequires:  pkgconfig(sailfishsecrets)
# The now-playing cover's system controls (Amber.Mpris, not Harbour-allowed: Lite leaves it out).
Requires:   amber-qml-plugin-mpris
BuildRequires:  pkgconfig(amber-qml-plugin-mpris)
%endif

%description
Native Sailfish OS client for Spotify, built on librespot and Spotify's Web API.
Premium accounts play locally, including from an encrypted offline store;
free accounts browse and control Spotify Connect devices. Not affiliated with
or supported by Spotify; the app asks each user for their own Developer Dashboard
Client ID.

%prep
%setup -q -n %{name}-%{version}

%build
# The Rust core is prebuilt by scripts/build-core.sh (see docs/build.md and
# docs/decisions/0007-rust-toolchain.md).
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
%qmake5 RUST_TRIPLE=%{rust_triple} CONFIG+=full %{store_config}
%else
%qmake5 RUST_TRIPLE=%{rust_triple} %{store_config}
%endif
%make_build

%install
%qmake5_install
strip %{buildroot}%{_bindir}/%{name}
desktop-file-install --delete-original --dir %{buildroot}%{_datadir}/applications \
    %{buildroot}%{_datadir}/applications/*.desktop
%if %{with full}
# The Full flavour's Sailjail permissions (Secrets, background playback's KeepAlive): not
# Harbour-allowed, so only here.
sed -i 's/^Permissions=.*/&;Secrets/' \
    %{buildroot}%{_datadir}/applications/%{name}.desktop
# Enabled for every user's session; the app itself does nothing until it has something to keep
# running (Phase 3's background playback).
mkdir -p %{buildroot}/usr/lib/systemd/user/post-user-session.target.wants
ln -s ../harbour-spotime.service \
    %{buildroot}/usr/lib/systemd/user/post-user-session.target.wants/harbour-spotime.service
%endif

%if %{with full}
# An update used to leave the old version running until the user closed and reopened the app.
# Stop the running instance (SIGTERM quits it cleanly) and start the new one in the background for
# each user who had it running; nobody else gets it started. Never fails the installation.
%posttrans
pids=""
uids=""
for proc in /proc/[0-9]*; do
    case "$(readlink "$proc/exe" 2>/dev/null)" in
        /usr/bin/harbour-spotime|"/usr/bin/harbour-spotime (deleted)")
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
            /usr/bin/gdbus call --session --timeout 60 --dest org.spotime.harbour-spotime \
            --object-path / --method org.spotime.harbourspotime.background \
            >/dev/null 2>&1 &) || :
    done
fi
exit 0

# Removing the app stops it too.
%preun
if [ "$1" = 0 ]; then
    for proc in /proc/[0-9]*; do
        case "$(readlink "$proc/exe" 2>/dev/null)" in
            /usr/bin/harbour-spotime|"/usr/bin/harbour-spotime (deleted)")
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
/usr/lib/systemd/user/harbour-spotime.service
/usr/lib/systemd/user/post-user-session.target.wants/harbour-spotime.service
%endif

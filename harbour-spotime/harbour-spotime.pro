# SPDX-License-Identifier: GPL-3.0-only
TARGET = harbour-spotime

VERSION = 0.1.0
DEFINES += APP_VERSION=\\\"$$VERSION\\\"

# i18n: id-based (qsTrId) like Jolla's apps. The base .ts carries the engineering English
# (//% comments); keep unfinished entries so it becomes the fallback .qm.
CONFIG += sailfishapp sailfishapp_i18n sailfishapp_i18n_idbased sailfishapp_i18n_unfinished c++14 link_pkgconfig
# sailfishapp listed explicitly: setting PKGCONFIG here otherwise drops it from the link line.
PKGCONFIG += sailfishapp

# The Rust core is built beforehand by scripts/build-core.sh into
# target/<rust triple>/release/libspotime_core.a; RUST_TRIPLE is passed by the spec file.
isEmpty(RUST_TRIPLE): RUST_TRIPLE = x86_64-unknown-linux-gnu
CORE_LIB = $$PWD/target/$$RUST_TRIPLE/release/libspotime_core.a
!exists($$CORE_LIB): error("Missing $$CORE_LIB - run scripts/build-core.sh first")

# Hardening beyond the SDK's optflags: full RELRO for the binary, which parses network data, and
# the stronger stack protection (the core gets the same in scripts/build-core.sh).
HARDENING_FLAGS = -fstack-protector-strong -D_FORTIFY_SOURCE=2
QMAKE_CXXFLAGS += $$HARDENING_FLAGS
QMAKE_LFLAGS += -Wl,-z,relro,-z,now

QT += dbus multimedia network

INCLUDEPATH += $$PWD/core/include
LIBS += $$CORE_LIB -lpthread -ldl -lm
PRE_TARGETDEPS += $$CORE_LIB

SOURCES += \
    bridge/dbusinterface.cpp \
    bridge/jsonlistmodel.cpp \
    bridge/listfilter.cpp \
    bridge/main.cpp \
    bridge/spotimebackend.cpp

HEADERS += \
    bridge/dbusinterface.h \
    bridge/jsonlistmodel.h \
    bridge/listfilter.h \
    bridge/spotimebackend.h

DISTFILES += \
    qml/harbour-spotime.qml \
    qml/cover/CoverPage.qml \
    qml/pages/*.qml \
    rpm/harbour-spotime.spec \
    harbour-spotime.desktop

SAILFISHAPP_ICONS = 86x86 108x108 128x128 172x172

# The GPL and the third-party notices (scripts/make-notices.py), shown by About (Phase 5).
licenses.files = LICENSE THIRD-PARTY-NOTICES.txt
licenses.path = /usr/share/$${TARGET}/licenses
INSTALLS += licenses

# Builds for GitHub may check there for a newer release (opt-in, ADR 0008); a store's build
# (`CONFIG+=store`) leaves it out.
!store: DEFINES += SPOTIME_UPDATE_CHECK

# Full flavour (ADR 0006): `qmake CONFIG+=full`. Adds Sailfish Secrets, the encrypted offline
# store and background playback, and the systemd user service that starts the app at login; the
# Lite build (Jolla Store rules) must not contain them.
full {
    DEFINES += SPOTIME_FULL
    # Sailfish Secrets (tokens, offline key) is a runtime dependency in the spec; nothing links
    # its client library yet (Phase 1's SecretStore adds `PKGCONFIG += sailfishsecrets` here).
    service.files = systemd/harbour-spotime.service
    service.path = /usr/lib/systemd/user
    INSTALLS += service
}

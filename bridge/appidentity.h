// SPDX-License-Identifier: AGPL-3.0-only
#pragma once

// The names that tell Threesea and Threesea D apart (ADR 0042): `qmake CONFIG+=linked` builds
// Threesea D, a linked device, which can sit beside Threesea on one phone. Its own package, data
// folder (Sailjail derives it from the application name), D-Bus service, Secrets collection and
// call notification category; the D-Bus interface is the same, under the other service.
#ifdef THREESEA_LINKED
#define THREESEA_APP_ID "harbour-threesail-d"
#define THREESEA_APP_NAME "Threesail D"
#define THREESEA_SECRETS_COLLECTION "harbourthreesaild"
#define THREESEA_CALL_CATEGORY "x-threesail-d.call"
#else
#define THREESEA_APP_ID "harbour-threesail"
#define THREESEA_APP_NAME "Threesail"
#define THREESEA_SECRETS_COLLECTION "harbourthreesail"
#define THREESEA_CALL_CATEGORY "x-threesail.call"
#endif
#define THREESEA_DBUS_SERVICE "org.threesail." THREESEA_APP_ID
#define THREESEA_DBUS_INTERFACE "org.threesail.harbourthreesail"
// The main QML keeps Threesea's file name in both builds; SailfishApp's pathToMainQml() would look
// for one named after the binary.
#define THREESEA_MAIN_QML "qml/harbour-threesail.qml"

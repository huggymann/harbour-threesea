// SPDX-License-Identifier: GPL-3.0-only
#ifndef DBUSINTERFACE_H
#define DBUSINTERFACE_H

#include <QObject>

// The session-bus entry point the .desktop launches through (X-Maemo-Service): a launch while
// the app is running without a window (the Full flavour's background playback, Phase 3) asks this
// instance to show its window instead of starting another. Service name follows Sailjail's
// OrganizationName.ApplicationName so the sandbox lets us own it.
class DBusInterface : public QObject
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.spotime.harbourspotime")

public:
    static const char *serviceName();
    static const char *objectPath();
    static const char *interfaceName();

    explicit DBusInterface(QObject *parent = nullptr);
    bool registerOnBus();

public slots:
    Q_SCRIPTABLE void activate();
    // Start without showing the window: the Full flavour's login service (systemd/).
    Q_SCRIPTABLE void background();

signals:
    void activateRequested();
    void backgroundRequested();
};

#endif // DBUSINTERFACE_H

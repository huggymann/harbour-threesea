// SPDX-License-Identifier: GPL-3.0-only
#include "dbusinterface.h"

#include <QDBusConnection>

const char *DBusInterface::serviceName()
{
    return "org.spotime.harbour-spotime";
}

const char *DBusInterface::objectPath()
{
    return "/";
}

const char *DBusInterface::interfaceName()
{
    return "org.spotime.harbourspotime";
}

DBusInterface::DBusInterface(QObject *parent)
    : QObject(parent)
{
}

bool DBusInterface::registerOnBus()
{
    QDBusConnection bus = QDBusConnection::sessionBus();
    if (!bus.registerObject(QString::fromLatin1(objectPath()), this, QDBusConnection::ExportScriptableSlots)) {
        qWarning("spotime: could not register D-Bus object"); // log-ok: a fixed text
        return false;
    }
    if (!bus.registerService(QString::fromLatin1(serviceName()))) {
        qWarning("spotime: could not own D-Bus name (another instance running?)"); // log-ok: a fixed text
        return false;
    }
    return true;
}

void DBusInterface::activate()
{
    emit activateRequested();
}

void DBusInterface::background()
{
    emit backgroundRequested();
}

// SPDX-License-Identifier: GPL-3.0-only
#include <QDBusConnection>
#include <QDBusMessage>
#include <QGuiApplication>
#include <QQmlContext>
#include <QQmlEngine>
#include <QQuickView>
#include <QScopedPointer>
#include <QSettings>
#include <QTimer>

#include <sailfishapp.h>

#include <spotime_core.h>

#include "dbusinterface.h"
#include "jsonlistmodel.h"
#include "listfilter.h"
#include "spotimebackend.h"

namespace {

// Qt and QML warnings also land in the core's outputs, beside its own lines.
QtMessageHandler previousMessageHandler = nullptr;

void forwardMessageToLog(QtMsgType type, const QMessageLogContext &context, const QString &message)
{
    // Only warnings and worse: Qt's debug/info stream would drown the core's lines.
    if (type != QtDebugMsg && type != QtInfoMsg) {
        spotime_core_log("warn", message.toUtf8().constData());
    }
    if (previousMessageHandler) {
        previousMessageHandler(type, context, message);
    }
}

void raiseWindow(QQuickView *view)
{
    view->showFullScreen();
    view->raise();
    view->requestActivate();
}

} // namespace

int main(int argc, char *argv[])
{
    QScopedPointer<QGuiApplication> app(SailfishApp::application(argc, argv));
    app->setApplicationVersion(QStringLiteral(APP_VERSION));

    previousMessageHandler = qInstallMessageHandler(forwardMessageToLog);

    qmlRegisterType<JsonListModel>("harbour.spotime", 1, 0, "JsonListModel");
    qmlRegisterType<ListFilter>("harbour.spotime", 1, 0, "ListFilter");

    QScopedPointer<QQuickView> view(SailfishApp::createView());
    SpotimeBackend *backend = new SpotimeBackend(view->engine());
    view->rootContext()->setContextProperty(QStringLiteral("backend"), backend);

    DBusInterface *dbus = new DBusInterface(view->engine());
    view->rootContext()->setContextProperty(QStringLiteral("dbus"), dbus);
    QObject::connect(dbus, &DBusInterface::activateRequested, view.data(), [&view]() { raiseWindow(view.data()); });
#ifdef SPOTIME_FULL
    // The login service's window-less start: the app runs (and later plays) without its window.
    QObject::connect(dbus, &DBusInterface::backgroundRequested, view.data(), [&view]() {
        app->setQuitOnLastWindowClosed(false);
        view->hide();
    });
#else
    view->rootContext()->setContextProperty(QStringLiteral("backgroundSupported"), false);
#endif

    view->setSource(SailfishApp::pathToMainQml());
    raiseWindow(view.data());
    // Own the name once the UI is loaded: a launch through D-Bus activation is queued until then,
    // and must reach the loaded UI. Another instance holding it gets the window request instead.
    if (!dbus->registerOnBus()) {
        QDBusConnection bus = QDBusConnection::sessionBus();
        bus.call(QDBusMessage::createMethodCall(QString::fromLatin1(DBusInterface::serviceName()),
                                                QString::fromLatin1(DBusInterface::objectPath()),
                                                QString::fromLatin1(DBusInterface::interfaceName()),
                                                QStringLiteral("activate")));
        return 0;
    }

    // The core starts in the event loop, so the window is up while it opens.
    QTimer::singleShot(0, backend, &SpotimeBackend::start);

    return app->exec();
}

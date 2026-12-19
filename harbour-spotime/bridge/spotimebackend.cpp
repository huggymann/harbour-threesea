// SPDX-License-Identifier: GPL-3.0-only
#include "spotimebackend.h"

#include <QCoreApplication>
#include <QDir>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>
#include <QMetaObject>
#include <QStandardPaths>
#include <QUrl>

namespace {

QString takeCoreString(char *s)
{
    const QString result = QString::fromUtf8(s);
    spotime_string_free(s);
    return result;
}

QString dataDir()
{
    return QStandardPaths::writableLocation(QStandardPaths::AppDataLocation);
}

// KEY=value files like /etc/sailfish-release.
QString releaseValue(const QString &file, const QString &key)
{
    QSettings release(file, QSettings::IniFormat);
    const QString value = release.value(key).toString();
    return value.isEmpty() ? QStringLiteral("unknown") : value;
}

} // namespace

SpotimeBackend::SpotimeBackend(QObject *parent)
    : QObject(parent)
{
    if (logLevel().isEmpty()) {
        setLogLevel(QStringLiteral("warn"));
    }
}

SpotimeBackend::~SpotimeBackend()
{
    stopCore();
}

QString SpotimeBackend::coreVersion() const
{
    return takeCoreString(spotime_core_version());
}

bool SpotimeBackend::full() const
{
#ifdef SPOTIME_FULL
    return true;
#else
    return false;
#endif
}

QString SpotimeBackend::clientId() const
{
    return QSettings().value(QStringLiteral("clientId")).toString();
}

void SpotimeBackend::setClientId(const QString &clientId)
{
    // A Spotify Client ID is 32 hex characters; anything else would only fail the login later.
    const QString trimmed = clientId.trimmed();
    if (trimmed == clientId && trimmed == QSettings().value(QStringLiteral("clientId")).toString()) {
        return;
    }
    QSettings().setValue(QStringLiteral("clientId"), trimmed);
    emit clientIdChanged();
}

QString SpotimeBackend::logLevel() const
{
    return QSettings().value(QStringLiteral("logLevel"), QStringLiteral("warn")).toString();
}

void SpotimeBackend::setLogLevel(const QString &level)
{
    const QString wanted = (level == QLatin1String("debug") || level == QLatin1String("info")) ? level
                                                                                               : QStringLiteral("warn");
    if (wanted == logLevel()) {
        return;
    }
    QSettings().setValue(QStringLiteral("logLevel"), wanted);
    emit logLevelChanged();
    // A running core takes it at once; a later start from the config.
    if (m_core) {
        QVariantMap args;
        args.insert(QStringLiteral("logLevel"), wanted);
        call(QStringLiteral("settings"), args);
    }
}

void SpotimeBackend::start()
{
    if (m_started) {
        return;
    }
    m_started = true;
    startCore();
}

void SpotimeBackend::retryStart()
{
    if (m_state != QLatin1String("error")) {
        return;
    }
    stopCore();
    m_state = QStringLiteral("starting");
    m_errorKind.clear();
    m_errorText.clear();
    emit stateChanged();
    startCore();
}

void SpotimeBackend::startCore()
{
    if (m_core) {
        return;
    }
    const QString dir = dataDir();
    QDir().mkpath(dir);
    m_core = spotime_core_start(startConfigJson().toUtf8().constData(),
                                &SpotimeBackend::onCoreMessage, this);
    if (!m_core) {
        // If the core could still say why, its `fatal` follows.
        fail(QStringLiteral("coreStart"));
        return;
    }
    refresh();
}

void SpotimeBackend::stopCore()
{
    if (m_core) {
        // Blocks until the core thread has stopped; no callbacks afterwards.
        spotime_core_stop(m_core);
        m_core = nullptr;
    }
}

void SpotimeBackend::fail(const QString &kind, const QString &detail)
{
    m_errorKind = kind;
    m_errorText = detail.isEmpty() ? kind : kind + QLatin1Char(' ') + detail;
    qWarning("spotime: startup failed: %s", qPrintable(m_errorText)); // log-ok: the app's own codes
    m_state = QStringLiteral("error");
    emit stateChanged();
}

void SpotimeBackend::refresh()
{
    QJSValue none;
    call(QStringLiteral("status"), QVariantMap(), none);
}

void SpotimeBackend::call(const QString &command, const QVariantMap &args, const QJSValue &callback)
{
    if (!m_core) {
        if (callback.isCallable()) {
            QJSValueList arguments;
            arguments << QJSValue(false) << QJSValue(QVariantMap())
                      << QJSValue(QStringLiteral("coreNotRunning")) << QJSValue(QString());
            callback.call(arguments);
        }
        return;
    }
    const quint64 id = m_nextId++;
    QJsonObject request = QJsonObject::fromVariantMap(args);
    // The command's arguments and the request's own fields share one object, so an argument
    // called "id" or "cmd" would be overwritten here and the core would refuse the request.
    if (request.contains(QStringLiteral("id")) || request.contains(QStringLiteral("cmd"))) {
        qWarning("spotime: argument named id or cmd in command %s", qPrintable(command)); // log-ok: a command name
    }
    request.insert(QStringLiteral("id"), static_cast<double>(id));
    request.insert(QStringLiteral("cmd"), command);
    if (callback.isCallable()) {
        m_callbacks.insert(id, callback);
    }
    const QByteArray json = QJsonDocument(request).toJson(QJsonDocument::Compact);
    spotime_core_send(m_core, json.constData());
}

void SpotimeBackend::onCoreMessage(void *userData, const char *json)
{
    // Core thread: copy and hand over to the GUI thread.
    auto *self = static_cast<SpotimeBackend *>(userData);
    QMetaObject::invokeMethod(self, "handleMessage", Qt::QueuedConnection, Q_ARG(QByteArray, QByteArray(json)));
}

void SpotimeBackend::handleMessage(const QByteArray &json)
{
    const QJsonObject message = QJsonDocument::fromJson(json).object();
    if (message.contains(QStringLiteral("event"))) {
        const QString name = message.value(QStringLiteral("event")).toString();
        if (name == QLatin1String("started")) {
            m_state = QStringLiteral("ready");
            m_errorKind.clear();
            m_errorText.clear();
            emit stateChanged();
        } else if (name == QLatin1String("fatal")) {
            const QJsonObject error = message;
            const QString kind = error.value(QStringLiteral("kind")).toString();
            // Only the core's own codes; anything else could say anything.
            fail(kind, kind == QLatin1String("internal") ? QString()
                                                         : error.value(QStringLiteral("message")).toString());
        }
        emit coreEvent(name, message.toVariantMap());
        return;
    }
    const quint64 id = static_cast<quint64>(message.value(QStringLiteral("reply")).toDouble());
    const bool ok = message.value(QStringLiteral("ok")).toBool();
    const QJsonObject result = message.value(QStringLiteral("result")).toObject();
    const QJsonObject error = message.value(QStringLiteral("error")).toObject();
    const QString kind = error.value(QStringLiteral("kind")).toString();
    const QString detail = error.value(QStringLiteral("message")).toString();

    // The start's status says whether the core could open its data; later ones don't move the state.
    if (m_state == QLatin1String("starting") && !ok) {
        fail(kind.isEmpty() ? QStringLiteral("core") : kind, detail);
    }
    if (kind == QLatin1String("authRequired")) {
        // Phase 1: tokens gone or refused; the UI shows Login.
    }

    QJSValue callback = m_callbacks.take(id);
    if (callback.isCallable()) {
        QJSValueList arguments;
        arguments << QJSValue(ok) << QJSValue(result.toVariantMap()) << QJSValue(kind) << QJSValue(detail);
        callback.call(arguments);
    }
}

QString SpotimeBackend::startConfigJson() const
{
    const QLocale locale = QLocale::system();
    const QStringList parts = locale.name().split(QLatin1Char('_'));
    QJsonObject config;
    config.insert(QStringLiteral("dataDir"), dataDir());
    config.insert(QStringLiteral("appVersion"), QCoreApplication::applicationVersion());
    config.insert(QStringLiteral("language"), parts.value(0));
    config.insert(QStringLiteral("logLevel"), logLevel());
    config.insert(QStringLiteral("full"), full());
    return QString::fromUtf8(QJsonDocument(config).toJson(QJsonDocument::Compact));
}

// SPDX-License-Identifier: GPL-3.0-only
#ifndef SPOTIMEBACKEND_H
#define SPOTIMEBACKEND_H

#include <QHash>
#include <QJSValue>
#include <QObject>
#include <QReadWriteLock>
#include <QSettings>
#include <QString>
#include <QVariantMap>
#include <QtGlobal>

#include <spotime_core.h>

// Single QObject owning the Rust core. No business logic here: requests are forwarded as JSON
// (docs/ffi.md); replies/events come back on the core thread and are re-posted to this thread.
// Phase 0: start-up, `status`, `settings`, and the QSettings values the UI keeps for the next
// phases (the Client ID is not secret; tokens go to Sailfish Secrets, never here).
class SpotimeBackend : public QObject
{
    Q_OBJECT
    Q_PROPERTY(QString coreVersion READ coreVersion CONSTANT)
    // starting | ready | error
    Q_PROPERTY(QString state READ state NOTIFY stateChanged)
    // The core's version, and whether this is the Full flavour (Secrets, offline store).
    Q_PROPERTY(bool full READ full CONSTANT)
    // State "error": what went wrong and its code, for support.
    Q_PROPERTY(QString errorKind READ errorKind NOTIFY stateChanged)
    Q_PROPERTY(QString errorText READ errorText NOTIFY stateChanged)
    // The Spotify Developer Dashboard Client ID the user entered (Setup). Not secret (PKCE).
    Q_PROPERTY(QString clientId READ clientId WRITE setClientId NOTIFY clientIdChanged)
    // How much goes to the system log: "warn" (default), "info", "debug". No level logs tokens,
    // e-mail addresses or track titles (AGENTS.md).
    Q_PROPERTY(QString logLevel READ logLevel WRITE setLogLevel NOTIFY logLevelChanged)

public:
    explicit SpotimeBackend(QObject *parent = nullptr);
    ~SpotimeBackend() override;

    QString coreVersion() const;
    QString state() const { return m_state; }
    QString errorKind() const { return m_errorKind; }
    QString errorText() const { return m_errorText; }
    bool full() const;
    QString clientId() const;
    void setClientId(const QString &clientId);
    QString logLevel() const;
    void setLogLevel(const QString &level);

    // Starts the core (once; the UI calls it from its start-up).
    Q_INVOKABLE void start();
    // Try again after a start that failed.
    Q_INVOKABLE void retryStart();
    // Calls `callback(ok, result, errorKind, errorMessage)` when the core replies.
    Q_INVOKABLE void call(const QString &command, const QVariantMap &args = QVariantMap(),
                          const QJSValue &callback = QJSValue());

signals:
    void stateChanged();
    void clientIdChanged();
    void logLevelChanged();
    // Any event from the core, as the UI may want it (authState, playbackState, …).
    void coreEvent(const QString &name, const QVariantMap &data);

private slots:
    // Internal: runs on the GUI thread, posted from the core thread.
    void handleMessage(const QByteArray &json);

private:
    static void onCoreMessage(void *userData, const char *json);
    void startCore();
    void stopCore();
    void fail(const QString &kind, const QString &detail = QString());
    void refresh();
    QString startConfigJson() const;

    SpotimeCore *m_core = nullptr;
    quint64 m_nextId = 1;
    QHash<quint64, QJSValue> m_callbacks;
    QString m_state = QStringLiteral("starting");
    QString m_errorKind;
    QString m_errorText;
    bool m_started = false;
};

#endif // SPOTIMEBACKEND_H

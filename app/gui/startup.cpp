// SPDX-License-Identifier: MIT
#include "startup.h"

#include <QCoreApplication>
#include <QLocalSocket>
#include <QPointer>
#include <QProcess>
#include <QSettings>
#include <QTimer>
#include <QWidget>

#include <algorithm>
#include <cstdlib>
#include <memory>
#include <utility>

#include "../sudohelper.h"

#ifdef Q_OS_UNIX
#include <unistd.h>
#endif

bool msigcStartHiddenRequested(const QStringList &args) {
    return args.contains(QStringLiteral("--start-hidden"));
}

QString msigcStartupSocketName() {
#ifdef Q_OS_UNIX
    return QStringLiteral("msi-gc-gui-%1").arg(static_cast<unsigned long>(::getuid()));
#else
    return QStringLiteral("msi-gc-gui");
#endif
}

bool msigcNotifyRunningInstance(const QString &socketName) {
    QLocalSocket socket;
    socket.connectToServer(socketName);
    if (!socket.waitForConnected(150)) return false;
    socket.write("show\n");
    socket.flush();
    socket.waitForBytesWritten(150);
    return true;
}

bool msigcIsApplyFailure(const QString &output) {
    return output.startsWith(QStringLiteral("error:"));
}

bool msigcShouldRevealWindow(bool hidden, const QStringList &applyOutputs) {
    if (!hidden) return true;
    return std::any_of(applyOutputs.cbegin(), applyOutputs.cend(), msigcIsApplyFailure);
}

namespace {

constexpr int kApplyTimeoutMs = 15000;

// Replays the saved LED/fan writes one at a time as child processes, so the
// GUI event loop is never blocked. A synchronous wait here used to freeze the
// window for the whole sudo timeout, twice on a stale credential.
class StartupApply : public QObject {
public:
    StartupApply(QWidget *window, bool hidden, std::function<void()> onFinished)
        : QObject(QCoreApplication::instance()),
          m_window(window),
          m_hidden(hidden),
          m_onFinished(std::move(onFinished)) {
        QSettings settings = msigcAppSettings();
        if (settings.value(QStringLiteral("start/applyLed"), true).toBool()) {
            if (msigcLedRgbOn(true)) {
                const QString lastRgb = msigcLedLastRgb(QString());
                if (!lastRgb.isEmpty()) {
                    m_queue.append({QStringLiteral("led"), QStringLiteral("set"),
                                    QStringLiteral("--bus=superio"),
                                    QStringLiteral("--rgb=") + lastRgb,
                                    QStringLiteral("--mode=") + QString::number(msigcLedLastMode(0)),
                                    QStringLiteral("--allow-writes")});
                }
            } else {
                m_queue.append({QStringLiteral("led"), QStringLiteral("off"),
                                QStringLiteral("--bus=superio"),
                                QStringLiteral("--allow-writes")});
            }
            if (msigcSharedLedSettings().contains(QStringLiteral("led/hddOn"))) {
                m_queue.append({QStringLiteral("led"), QStringLiteral("hdd"),
                                msigcLedHddOn(true) ? QStringLiteral("--on")
                                                    : QStringLiteral("--off"),
                                QStringLiteral("--allow-writes")});
            }
        }
        if (settings.value(QStringLiteral("start/applyFan"), true).toBool()) {
            const QString fanPoints = msigcFanLastPoints();
            if (!fanPoints.isEmpty()) {
                m_queue.append({QStringLiteral("fan"), QStringLiteral("apply"),
                                QStringLiteral("--custom-points=") + fanPoints,
                                QStringLiteral("--allow-writes")});
            }
        }
    }

    void start() { runNext(); }

private:
    // Same invocation rules as msigcRunSudoCli, minus the interactive prompt:
    // a password dialog during startup would block the launch just as badly.
    static void buildInvocation(const QStringList &args, QString &program,
                                QStringList &argv, QString &stdinData) {
        const QString cachedPass = msigcGetCachedPassword();
        const bool isPackagedPolkit = msigcHasPolkit() && (std::getenv("MSI_GC_BIN") == nullptr);
        if (!cachedPass.isEmpty()) {
            program = QStringLiteral("sudo");
            argv << QStringLiteral("-S") << QStringLiteral("-p") << QString()
                 << msigcSudoCliPath() << args;
            stdinData = cachedPass + QLatin1Char('\n');
        } else if (isPackagedPolkit) {
            program = QStringLiteral("pkexec");
            argv << QStringLiteral("/usr/bin/msi-gc") << args;
        } else {
            program = QStringLiteral("sudo");
            argv << QStringLiteral("-n") << msigcSudoCliPath() << args;
        }
    }

    void runNext() {
        if (m_queue.isEmpty()) {
            finish();
            return;
        }
        const QStringList args = m_queue.takeFirst();
        QString program;
        QStringList argv;
        QString stdinData;
        buildInvocation(args, program, argv, stdinData);

        m_proc = new QProcess(this);
        m_timedOut = false;
        m_timeout = new QTimer(this);
        m_timeout->setSingleShot(true);
        m_timeout->setInterval(kApplyTimeoutMs);
        connect(m_timeout, &QTimer::timeout, this, [this] {
            if (!m_proc) return;
            m_timedOut = true;
            m_proc->kill();
        });
        connect(m_proc, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished),
                this, [this](int, QProcess::ExitStatus) { onProcessDone(); });
        connect(m_proc, &QProcess::errorOccurred, this, [this](QProcess::ProcessError error) {
            if (error == QProcess::FailedToStart) onProcessDone();
        });

        m_proc->start(program, argv);
        if (!stdinData.isEmpty()) {
            m_proc->write(stdinData.toUtf8());
            m_proc->closeWriteChannel();
        }
        m_timeout->start();
    }

    void onProcessDone() {
        if (!m_proc || m_proc->state() != QProcess::NotRunning) return;
        if (m_timeout) {
            m_timeout->stop();
            m_timeout->deleteLater();
            m_timeout = nullptr;
        }
        const QString out = QString::fromLocal8Bit(m_proc->readAllStandardOutput()).trimmed();
        const QString err = QString::fromLocal8Bit(m_proc->readAllStandardError()).trimmed();
        m_proc->deleteLater();
        m_proc = nullptr;

        QString result = out;
        if (m_timedOut) {
            result = QStringLiteral("error: backend timed out");
        } else if (result.isEmpty()) {
            result = err.isEmpty() ? QStringLiteral("error: empty backend output")
                                   : QStringLiteral("error: ") + err;
        }
        msigcLog("startup apply", result);
        m_outputs.append(result);
        runNext();
    }

    void finish() {
        bool anyFailure = false;
        for (const QString &out : m_outputs) {
            if (msigcIsApplyFailure(out)) {
                anyFailure = true;
                msigcLogStartupApplyFailure(out);
            }
        }
        if (anyFailure && m_hidden && m_window) m_window->show();
        if (m_onFinished) m_onFinished();
        deleteLater();
    }

    QPointer<QWidget> m_window;
    bool m_hidden;
    std::function<void()> m_onFinished;
    QList<QStringList> m_queue;
    QStringList m_outputs;
    QProcess *m_proc = nullptr;
    QTimer *m_timeout = nullptr;
    bool m_timedOut = false;
};

} // namespace

void msigcApplySavedHardwareState(QWidget *window, bool hidden,
                                  std::function<void()> onFinished) {
    auto *apply = new StartupApply(window, hidden, std::move(onFinished));
    apply->start();
}

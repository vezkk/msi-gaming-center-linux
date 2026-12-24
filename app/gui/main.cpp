// SPDX-License-Identifier: MIT
// msi-gc-gui: Qt6 control-panel shell for the MSI Gaming Center Linux port.
// Tabs shell out to the `msi-gc` Rust CLI (see ../crates/cli).
// Writes (LED Apply, LED on/off, HDD LED, Fan Apply) and Super-IO LED status
// reads elevate via runSudoCli(); other reads are free. The backend still
// enforces its own WriteGate (root + MSI model match), so writes fail closed
// with a clear message.
// Log style: every tab's CLI output area is HIDDEN unless the user enables
// "Enable logs" in the Settings tab; then the log appears under the buttons.

#include <QApplication>
#include <QDebug>
#include <QLocalServer>
#include <QLocalSocket>
#include <QSettings>
#include <QTimer>

#include "../sudohelper.h"
#include "ledtab.h"
#include "mainwindow.h"
#include "startup.h"

int main(int argc, char **argv) {
    QApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("MSI Gaming Center (Linux)"));
    app.setApplicationVersion(QStringLiteral("0.1.0"));
    app.setOrganizationName(QStringLiteral("msi-gc-linux"));
    msigcLog("startup", "gui starting, trace v6 active");

    const QStringList args = app.arguments();
    const bool smoke = args.contains(QStringLiteral("--smoke"));
    const bool selftest = args.contains(QStringLiteral("--selftest"));
    const bool hidden = msigcStartHiddenRequested(args);

    if (selftest) {
        // Widget-level regression test, no hardware/CLI touched.
        // Run headless: QT_QPA_PLATFORM=offscreen msi-gc-gui --selftest
        const int r = LedTab::runToggleSelfTest();
        if (r != 0) return r;
        const int r2 = LedTab::runEffectButtonsSelfTest();
        if (r2 != 0) return r2;
        return LedTab::runStateSyncSelfTest();
    }

    // Fold the legacy GUI/tray config files into one store before any tab
    // reads a setting. Safe to call on every launch.
    msigcMigrateLegacySettings();

    MainWindow window;

    if (smoke) {
        // Construction-only smoke test (used with QT_QPA_PLATFORM=offscreen).
        QTimer::singleShot(0, &app, &QApplication::quit);
        if (app.exec() != 0) qWarning() << "smoke run failed";
        return 0;
    }

    // Single instance: try to own the socket. Only remove a stale socket
    // after listen and notify both failed, so a live instance is never evicted.
    const QString socketName = msigcStartupSocketName();
    QLocalServer server;
    bool serverReady = server.listen(socketName);
    if (!serverReady) {
        if (msigcNotifyRunningInstance(socketName)) return 0;
        server.removeServer(socketName);
        serverReady = server.listen(socketName);
    }
    if (serverReady) {
        QObject::connect(&server, &QLocalServer::newConnection, [&window, &server] {
            while (QLocalSocket *client = server.nextPendingConnection()) {
                client->readAll();
                client->disconnectFromServer();
                client->deleteLater();
            }
            window.show();
            window.raise();
            window.activateWindow();
        });
    } else {
        msigcLogStartupApplyFailure(QStringLiteral("error: single-instance server unavailable"));
    }

    // Replay saved LED/fan state to hardware after the event loop starts, as
    // child processes: the window opens and stays responsive even when a
    // privileged write hangs. Failures reach the startup log, and a hidden
    // start is revealed when an apply fails.
    QTimer::singleShot(0, &app, [&window, hidden] {
        msigcApplySavedHardwareState(&window, hidden, [&window] {
            QTimer::singleShot(0, &window, [&window] { window.refreshLedState(); });
        });
    });

    // Exit automation (each opt-in via Settings).
    QObject::connect(&app, &QApplication::aboutToQuit, [] {
        QSettings s = msigcAppSettings();
        if (s.value(QStringLiteral("exit/ledOff"), false).toBool()) {
            msigcRunSudoCli({QStringLiteral("led"), QStringLiteral("off"),
                             QStringLiteral("--bus=superio"), QStringLiteral("--allow-writes")});
        }
        if (s.value(QStringLiteral("exit/restoreFans"), false).toBool()) {
            msigcRunSudoCli({QStringLiteral("fan"), QStringLiteral("restore"),
                             QStringLiteral("--allow-writes")});
        }
    });

    if (!hidden || !serverReady) window.show();
    return app.exec();
}

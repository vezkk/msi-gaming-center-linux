// SPDX-License-Identifier: MIT
#ifndef MSIGC_STARTUP_H
#define MSIGC_STARTUP_H

#include <QString>
#include <QStringList>

#include <functional>

class QWidget;

/// True when the GUI was launched by the XDG autostart entry.
bool msigcStartHiddenRequested(const QStringList &args);

/// Per-user local socket name used for the single-instance guard.
QString msigcStartupSocketName();

/// Ask the running instance to show its window. True when one was found.
bool msigcNotifyRunningInstance(const QString &socketName);

/// CLI write failures are reported with an `error:` prefix.
bool msigcIsApplyFailure(const QString &output);

/// Hidden starts stay hidden unless an apply failed or no server is available.
bool msigcShouldRevealWindow(bool hidden, const QStringList &applyOutputs);

/// Replay the saved LED/fan state to hardware without blocking the GUI thread:
/// each privileged write runs as a child process with a hard timeout. Failures
/// reach the startup log, and a hidden start is revealed when an apply fails.
/// `onFinished` runs after the last replay command (also when the queue is
/// empty) so the UI can re-read the authoritative hardware state.
void msigcApplySavedHardwareState(QWidget *window, bool hidden,
                                  std::function<void()> onFinished = {});

#endif // MSIGC_STARTUP_H

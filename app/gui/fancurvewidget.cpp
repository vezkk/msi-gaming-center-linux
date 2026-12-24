// SPDX-License-Identifier: MIT
#include "fancurvewidget.h"
#include <QAction>
#include <QFont>
#include <QFontMetrics>
#include <QLinearGradient>
#include <QMenu>
#include <QMessageBox>
#include <QPainter>
#include <QPainterPath>
#include <QRegularExpression>
#include <algorithm>
#include <cmath>

FanCurveWidget::FanCurveWidget(QWidget *parent) : QWidget(parent) {
    setMinimumSize(480, 297);
    setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Expanding);
    setMouseTracking(true);
    setFocusPolicy(Qt::StrongFocus);
    resetToDefault();
}

void FanCurveWidget::resetToDefault() {
    setPresetBalanced();
}

void FanCurveWidget::setPresetSilent() {
    m_points = { {0, 0}, {40, 0}, {55, 15}, {65, 25}, {75, 45}, {85, 65}, {95, 100} };
    m_selectedIndex = -1;
    update();
    emit curveChanged();
}

void FanCurveWidget::setPresetBalanced() {
    m_points = { {0, 20}, {35, 25}, {50, 35}, {65, 50}, {75, 65}, {85, 85}, {95, 100} };
    m_selectedIndex = -1;
    update();
    emit curveChanged();
}

void FanCurveWidget::setPresetPerformance() {
    m_points = { {0, 30}, {35, 40}, {50, 55}, {65, 70}, {75, 85}, {85, 100}, {95, 100} };
    m_selectedIndex = -1;
    update();
    emit curveChanged();
}

void FanCurveWidget::setPresetFullSpeed() {
    m_points = { {0, 100}, {20, 100}, {40, 100}, {60, 100}, {75, 100}, {85, 100}, {95, 100} };
    m_selectedIndex = -1;
    update();
    emit curveChanged();
}

void FanCurveWidget::setPresetOemGaming() {
    m_points = { {50, 20}, {66, 40}, {82, 45}, {84, 60}, {88, 70}, {90, 75}, {95, 100} };
    m_selectedIndex = -1;
    update();
    emit curveChanged();
}

void FanCurveWidget::setPresetOemSilent() {
    m_points = { {0, 20}, {40, 20}, {55, 20}, {65, 20}, {75, 28}, {80, 35}, {95, 35} };
    m_selectedIndex = -1;
    update();
    emit curveChanged();
}

const QVector<CurvePoint>& FanCurveWidget::points() const {
    return m_points;
}

void FanCurveWidget::setPoints(const QVector<CurvePoint>& pts) {
    if (pts.size() < 2) return;
    m_points = pts;
    std::sort(m_points.begin(), m_points.end(), [](const CurvePoint &a, const CurvePoint &b) {
        return a.temp < b.temp;
    });
    m_selectedIndex = -1;
    update();
    emit curveChanged();
}

QString FanCurveWidget::toPointsString() const {
    QStringList parts;
    for (const auto &p : m_points) {
        parts << QStringLiteral("%1:%2").arg(p.temp).arg(p.duty);
    }
    return parts.join(QLatin1Char(','));
}

bool FanCurveWidget::fromPointsString(const QString &str) {
    QVector<CurvePoint> pts;
    const QStringList tokens = str.split(QRegularExpression(QStringLiteral("[,;\\s]+")), Qt::SkipEmptyParts);
    for (const QString &tok : tokens) {
        const int idx = tok.indexOf(QLatin1Char(':'));
        if (idx <= 0) continue;
        bool ok1 = false, ok2 = false;
        int t = tok.left(idx).toInt(&ok1);
        int d = tok.mid(idx + 1).toInt(&ok2);
        if (ok1 && ok2 && t >= 0 && t <= 120 && d >= 0 && d <= 100) {
            pts.append({t, d});
        }
    }
    if (pts.size() >= 2) {
        setPoints(pts);
        return true;
    }
    return false;
}

int FanCurveWidget::liveTemp() const {
    return m_liveTemp;
}

void FanCurveWidget::setLiveTemp(int temp) {
    m_liveTemp = (temp < 0) ? -1 : qBound(0, temp, 100);
    update();
}

int FanCurveWidget::dutyForTemp(int temp) const {
    if (m_points.isEmpty()) return 0;
    if (temp <= m_points.first().temp) return m_points.first().duty;
    if (temp >= m_points.last().temp) return m_points.last().duty;
    for (int i = 0; i < m_points.size() - 1; ++i) {
        const auto &a = m_points[i];
        const auto &b = m_points[i + 1];
        if (temp >= a.temp && temp <= b.temp) {
            if (b.temp == a.temp) return a.duty;
            double frac = static_cast<double>(temp - a.temp) / (b.temp - a.temp);
            return qBound(0, qRound(a.duty + frac * (b.duty - a.duty)), 100);
        }
    }
    return m_points.last().duty;
}

void FanCurveWidget::addPointAt(int temp, int duty) {
    if (m_points.size() >= 7) return;
    temp = qBound(0, temp, 100);
    duty = qBound(0, duty, 100);
    for (const auto &p : m_points) {
        if (qAbs(p.temp - temp) < 2) return;
    }
    m_points.append({temp, duty});
    std::sort(m_points.begin(), m_points.end(), [](const CurvePoint &a, const CurvePoint &b) {
        return a.temp < b.temp;
    });
    m_selectedIndex = -1;
    update();
    emit curveChanged();
}

void FanCurveWidget::removeSelectedPoint() {
    if (m_selectedIndex >= 0 && m_selectedIndex < m_points.size() && m_points.size() > 2) {
        m_points.removeAt(m_selectedIndex);
        m_selectedIndex = -1;
        m_dragIndex = -1;
        update();
        emit curveChanged();
        }
}

void FanCurveWidget::removePointNear(int temp) {
    if (m_points.size() <= 2) return;
    int bestIdx = -1;
    int bestDist = 999;
    for (int i = 0; i < m_points.size(); ++i) {
        int d = qAbs(m_points[i].temp - temp);
        if (d < bestDist) {
            bestDist = d;
            bestIdx = i;
        }
    }
    if (bestIdx >= 0) {
        m_points.removeAt(bestIdx);
        m_selectedIndex = -1;
        update();
        emit curveChanged();
        }
}

QRectF FanCurveWidget::plotArea() const {
    return QRectF(m_leftMargin, m_topMargin,
                  width() - m_leftMargin - m_rightMargin,
                  height() - m_topMargin - m_bottomMargin);
}

QPointF FanCurveWidget::toWidgetPos(int temp, int duty) const {
    // Keep curve handles inside the plot border, so extreme points (0%/100%,
    // 0°C/100°C) render as whole circles instead of half-clipped dots. The
    // value mapping stays linear between the inset edges.
    const qreal xPad = 10.0;
    const qreal yPad = 10.0;
    QRectF r = plotArea().adjusted(xPad, yPad, -xPad, -yPad);
    qreal x = r.left() + (static_cast<qreal>(temp) / 100.0) * r.width();
    qreal y = r.bottom() - (static_cast<qreal>(duty) / 100.0) * r.height();
    return QPointF(x, y);
}

void FanCurveWidget::fromWidgetPos(const QPointF &pos, int &temp, int &duty) const {
    const qreal xPad = 10.0;
    const qreal yPad = 10.0;
    QRectF r = plotArea().adjusted(xPad, yPad, -xPad, -yPad);
    qreal tx = ((pos.x() - r.left()) / r.width()) * 100.0;
    qreal ty = ((r.bottom() - pos.y()) / r.height()) * 100.0;
    temp = qBound(0, qRound(tx), 100);
    duty = qBound(0, qRound(ty), 100);
}

int FanCurveWidget::hitTest(const QPointF &pos) const {
    const qreal radiusSq = 12.0 * 12.0;
    for (int i = 0; i < m_points.size(); ++i) {
        QPointF ptPos = toWidgetPos(m_points[i].temp, m_points[i].duty);
        qreal dx = pos.x() - ptPos.x();
        qreal dy = pos.y() - ptPos.y();
        if (dx * dx + dy * dy <= radiusSq) {
            return i;
        }
    }
    return -1;
}

namespace {
qreal distanceToSegment(const QPointF &p, const QPointF &a, const QPointF &b) {
    const qreal dx = b.x() - a.x();
    const qreal dy = b.y() - a.y();
    const qreal lenSq = dx * dx + dy * dy;
    if (lenSq <= 0) return std::hypot(p.x() - a.x(), p.y() - a.y());
    const qreal t = qBound(0.0, ((p.x() - a.x()) * dx + (p.y() - a.y()) * dy) / lenSq, 1.0);
    return std::hypot(p.x() - (a.x() + t * dx), p.y() - (a.y() + t * dy));
}
} // namespace

int FanCurveWidget::curveHitTest(const QPointF &pos) const {
    if (m_points.size() < 2) return -1;

    const QRectF plot = plotArea();
    const QPointF first = toWidgetPos(m_points.first().temp, m_points.first().duty);
    const QPointF last = toWidgetPos(m_points.last().temp, m_points.last().duty);

    int bestIdx = -1;
    qreal bestDist = 10.0;
    auto consider = [&](const QPointF &a, const QPointF &b, int idx) {
        const qreal d = distanceToSegment(pos, a, b);
        if (d <= bestDist) {
            bestDist = d;
            bestIdx = idx;
        }
    };

    consider(QPointF(plot.left(), first.y()), first, 0);
    for (int i = 0; i < m_points.size() - 1; ++i) {
        consider(toWidgetPos(m_points[i].temp, m_points[i].duty),
                 toWidgetPos(m_points[i + 1].temp, m_points[i + 1].duty), i);
    }
    consider(last, QPointF(plot.right(), last.y()), m_points.size() - 2);
    return bestIdx;
}

void FanCurveWidget::paintEvent(QPaintEvent *) {
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing, true);

    const QColor accent(0, 210, 255);
    QRectF plot = plotArea();
    const QRectF outer = rect().adjusted(2, 2, -2, -2);

    // Card + plot panels, both with softly rounded corners.
    p.setPen(QPen(QColor(36, 43, 53), 1));
    p.setBrush(QColor(18, 21, 26));
    p.drawRoundedRect(outer, 8, 8);

    p.setPen(QPen(QColor(48, 54, 61), 1));
    p.setBrush(QColor(14, 18, 24));
    p.drawRoundedRect(plot, 6, 6);

    // Grid first, labels second, so the curve never draws over text/grid.
    QFont tickFont = font();
    tickFont.setPointSize(8);
    p.setFont(tickFont);

    const QPen minorGrid(QColor(28, 35, 44, 90), 1, Qt::SolidLine);
    const QPen majorGrid(QColor(42, 50, 62, 160), 1, Qt::SolidLine);
    for (int duty = 0; duty <= 100; duty += 10) {
        qreal y = plot.bottom() - (duty / 100.0) * plot.height();
        p.setPen((duty % 20 == 0) ? majorGrid : minorGrid);
        p.drawLine(QPointF(plot.left(), y), QPointF(plot.right(), y));
    }
    for (int temp = 0; temp <= 100; temp += 10) {
        qreal x = plot.left() + (temp / 100.0) * plot.width();
        p.setPen((temp % 20 == 0) ? majorGrid : minorGrid);
        p.drawLine(QPointF(x, plot.top()), QPointF(x, plot.bottom()));
    }

    p.setPen(QColor(139, 148, 158));
    for (int duty = 0; duty <= 100; duty += 20) {
        qreal y = plot.bottom() - (duty / 100.0) * plot.height();
        QString label = QStringLiteral("%1%").arg(duty);
        QRectF textRect(0, y - 8, m_leftMargin - 6, 16);
        p.drawText(textRect, Qt::AlignRight | Qt::AlignVCenter, label);
    }
    for (int temp = 0; temp <= 100; temp += 20) {
        qreal x = plot.left() + (temp / 100.0) * plot.width();
        QString label = QStringLiteral("%1°").arg(temp);
        // Shift the edge labels inward so they stay inside the card.
        qreal lx = qBound(12.0, x - 15.0, plot.right() - 42.0);
        QRectF textRect(lx, plot.bottom() + 4, 30, 16);
        p.drawText(textRect, Qt::AlignCenter, label);
    }

    QFont titleFont = font();
    titleFont.setPointSize(8);
    titleFont.setBold(true);
    p.setFont(titleFont);
    p.setPen(QColor(160, 170, 185));
    p.drawText(QRectF(plot.left(), height() - 20, plot.width(), 16),
               Qt::AlignCenter, tr("Temperature (°C)"));
    p.drawText(QRectF(m_leftMargin - 2, 4, plot.width(), 14),
               Qt::AlignLeft, tr("Fan Speed (%)"));

    if (m_points.size() < 2) return;

    // Curve extended flat to both plot edges; handles sit inside the
    // border, so the terminal segments end cleanly at the plot edges.
    QPainterPath curvePath;
    QPointF firstPos = toWidgetPos(m_points.first().temp, m_points.first().duty);
    QPointF lastPos = toWidgetPos(m_points.last().temp, m_points.last().duty);
    curvePath.moveTo(plot.left(), firstPos.y());
    curvePath.lineTo(firstPos);
    for (int i = 1; i < m_points.size(); ++i) {
        curvePath.lineTo(toWidgetPos(m_points[i].temp, m_points[i].duty));
    }
    curvePath.lineTo(plot.right(), lastPos.y());

    // Live operating point first, so editable handles always win ties.
    if (m_liveTemp >= 0) {
        const int curDuty = dutyForTemp(m_liveTemp);
        const QPointF livePos = toWidgetPos(m_liveTemp, curDuty);

        p.setPen(QPen(QColor(255, 170, 0, 70), 1, Qt::DashLine));
        p.drawLine(QPointF(livePos.x(), plot.top()), QPointF(livePos.x(), plot.bottom()));
        p.drawLine(QPointF(plot.left(), livePos.y()), QPointF(livePos.x(), livePos.y()));

        p.setPen(QPen(QColor(255, 170, 0), 2));
        p.setBrush(QColor(255, 170, 0, 55));
        p.drawEllipse(livePos, 9, 9);
        p.setBrush(QColor(255, 170, 0));
        p.drawEllipse(livePos, 4, 4);
    }

    // Area fill clipped to the plot, fading to transparent at the bottom.
    QPainterPath fillPath(curvePath);
    fillPath.lineTo(plot.right(), plot.bottom());
    fillPath.lineTo(plot.left(), plot.bottom());
    fillPath.closeSubpath();

    QLinearGradient grad(0, plot.top(), 0, plot.bottom());
    grad.setColorAt(0.0, QColor(0, 210, 255, 55));
    grad.setColorAt(0.55, QColor(0, 210, 255, 28));
    grad.setColorAt(1.0, QColor(0, 210, 255, 4));
    p.save();
    p.setClipRect(plot);
    p.setBrush(grad);
    p.setPen(Qt::NoPen);
    p.drawPath(fillPath);

    // Glow pass then a crisp core line.
    p.setPen(QPen(QColor(0, 210, 255, 45), 8, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    p.setBrush(Qt::NoBrush);
    p.drawPath(curvePath);
    p.setPen(QPen(accent, 2.75, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    p.drawPath(curvePath);
    p.restore();

    for (int i = 0; i < m_points.size(); ++i) {
        QPointF ptPos = toWidgetPos(m_points[i].temp, m_points[i].duty);
        bool isSelected = (i == m_selectedIndex);
        bool isHovered = (i == m_hoverIndex);
        bool isDragged = (i == m_dragIndex);

        if (isSelected || isHovered || isDragged) {
            p.setPen(Qt::NoPen);
            p.setBrush(QColor(0, 210, 255, 70));
            p.drawEllipse(ptPos, 12, 12);
        }

        p.setPen(QPen(QColor(13, 17, 23), 2));
        p.setBrush(isSelected ? QColor(200, 240, 255) : QColor(240, 250, 255));
        p.drawEllipse(ptPos, 6, 6);
    }

    int tipIdx = (m_dragIndex >= 0) ? m_dragIndex : m_hoverIndex;
    if (tipIdx >= 0 && tipIdx < m_points.size()) {
        const auto &pt = m_points[tipIdx];
        QPointF ptPos = toWidgetPos(pt.temp, pt.duty);
        QString text = QStringLiteral(" %1°C  ·  %2% ").arg(pt.temp).arg(pt.duty);
        QFont tipFont = font();
        tipFont.setPointSize(9);
        tipFont.setBold(true);
        QFontMetrics fm(tipFont);
        int tw = fm.horizontalAdvance(text) + 12;
        int th = fm.height() + 8;

        qreal tipX = ptPos.x() - tw / 2.0;
        qreal tipY = ptPos.y() - th - 12.0;
        if (tipY < plot.top() + 4) tipY = ptPos.y() + 12.0;
        if (tipX < plot.left() + 4) tipX = plot.left() + 4;
        if (tipX + tw > plot.right() - 4) tipX = plot.right() - tw - 4;

        QRectF tipRect(tipX, tipY, tw, th);
        p.setPen(QPen(accent, 1.5));
        p.setBrush(QColor(24, 28, 36, 240));
        p.drawRoundedRect(tipRect, 4, 4);

        p.setPen(Qt::white);
        p.setFont(tipFont);
        p.drawText(tipRect, Qt::AlignCenter, text);
    }
}

void FanCurveWidget::mousePressEvent(QMouseEvent *e) {
    if (e->button() == Qt::LeftButton) {
        int hit = hitTest(e->position());
        if (hit >= 0) {
            m_dragIndex = hit;
            m_selectedIndex = hit;
            setCursor(Qt::ClosedHandCursor);
            update();
        } else {
            m_selectedIndex = -1;
            update();
        }
    }
}

void FanCurveWidget::mouseMoveEvent(QMouseEvent *e) {
    if (m_dragIndex >= 0 && (e->buttons() & Qt::LeftButton)) {
        int newTemp = 0, newDuty = 0;
        fromWidgetPos(e->position(), newTemp, newDuty);

        int minTemp = (m_dragIndex > 0) ? m_points[m_dragIndex - 1].temp + 1 : 0;
        int maxTemp = (m_dragIndex < m_points.size() - 1) ? m_points[m_dragIndex + 1].temp - 1 : 100;
        newTemp = qBound(minTemp, newTemp, maxTemp);
        newDuty = qBound(0, newDuty, 100);

        m_points[m_dragIndex].temp = newTemp;
        m_points[m_dragIndex].duty = newDuty;
        update();
        emit curveChanged();
    } else {
        int hit = hitTest(e->position());
        if (hit != m_hoverIndex) {
            m_hoverIndex = hit;
            setCursor(hit >= 0 ? Qt::PointingHandCursor : Qt::ArrowCursor);
            update();
        }
    }
}

void FanCurveWidget::mouseReleaseEvent(QMouseEvent *e) {
    if (e->button() == Qt::LeftButton && m_dragIndex >= 0) {
        m_dragIndex = -1;
        setCursor(hitTest(e->position()) >= 0 ? Qt::PointingHandCursor : Qt::ArrowCursor);
        update();
    }
}

void FanCurveWidget::mouseDoubleClickEvent(QMouseEvent *e) {
    if (e->button() != Qt::LeftButton) return;
    if (curveHitTest(e->position()) < 0) return;
    if (m_points.size() >= 7) {
        QMessageBox::information(
            this,
            tr("Fan curve point limit"),
            tr("This hardware supports a maximum of 7 control points. "
               "Right-click an existing point and choose Delete Point before adding a new one."));
        return;
    }

    int t = 0, d = 0;
    fromWidgetPos(e->position(), t, d);
    addPointAt(t, d);
}

void FanCurveWidget::contextMenuEvent(QContextMenuEvent *e) {
    const int hit = hitTest(e->pos());
    if (hit < 0) return;

    m_selectedIndex = hit;
    QMenu menu(this);
    QAction *delAct = menu.addAction(tr("Delete Point (%1°C, %2%)").arg(m_points[hit].temp).arg(m_points[hit].duty));
    delAct->setEnabled(m_points.size() > 2);
    connect(delAct, &QAction::triggered, this, &FanCurveWidget::removeSelectedPoint);
    menu.exec(e->globalPos());
}

void FanCurveWidget::keyPressEvent(QKeyEvent *e) {
    if ((e->key() == Qt::Key_Delete || e->key() == Qt::Key_Backspace) && m_selectedIndex >= 0) {
        removeSelectedPoint();
    } else {
        QWidget::keyPressEvent(e);
    }
}

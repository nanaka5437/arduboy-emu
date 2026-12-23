// FramePacer — turns a millisecond timer into an exact 60 Hz frame clock.
//
// QTimer only counts whole milliseconds, so a 16 ms timer fires 62.5 times per
// second. Asking due() on each tick skips the surplus ticks.
#pragma once

#include <QElapsedTimer>

class FramePacer {
public:
    // True if the next frame should run now.
    bool due() {
        if (!m_clock.isValid())
            m_clock.start();
        const qint64 now = m_clock.nsecsElapsed();
        if (now < m_next)
            return false;
        m_next += kFrameNs;
        // After a stall (dialog, suspended app) continue from now on instead of
        // running the missed frames in fast motion.
        if (now - m_next > kMaxLagNs)
            m_next = now + kFrameNs;
        return true;
    }

private:
    static constexpr qint64 kFrameNs = 1000000000LL / 60;
    static constexpr qint64 kMaxLagNs = 100000000LL;

    QElapsedTimer m_clock;
    qint64 m_next = 0;
};

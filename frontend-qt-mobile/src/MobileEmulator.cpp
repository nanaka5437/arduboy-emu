#include "MobileEmulator.h"

#include <QCryptographicHash>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QNetworkRequest>
#include <QMutexLocker>
#include <QPainter>
#include <QSaveFile>
#include <QStandardPaths>
#include <QTimer>
#include <QUrl>

namespace {
constexpr int kFrameIntervalMs = 16;
constexpr float kAudioVolume = 0.15f;
constexpr qint64 kMaximumRemoteRomBytes = 2 * 1024 * 1024;
constexpr qint64 kMaximumPickedRomBytes = 48 * 1024 * 1024; // .arduboy with FX data

// The core picks the format from the extension, which a content provider or a
// download URL may not supply.
QString romExtension(const QByteArray &rom) {
    if (rom.startsWith("PK"))
        return QStringLiteral(".arduboy");
    if (rom.startsWith("\x7f" "ELF"))
        return QStringLiteral(".elf");
    return QStringLiteral(".hex");
}
}

MobileEmulator::MobileEmulator(QQuickItem *parent) : QQuickPaintedItem(parent), m_audio(this) {
    setAntialiasing(false);
    setRenderTarget(QQuickPaintedItem::FramebufferObject);
    m_audio.start(44100);
    m_network = new QNetworkAccessManager(this);
    m_timer = new QTimer(this);
    m_timer->setTimerType(Qt::PreciseTimer);
    connect(m_timer, &QTimer::timeout, this, &MobileEmulator::tick);
    m_timer->start(kFrameIntervalMs);
    // Android may kill a background app without running any destructor.
    connect(qGuiApp, &QGuiApplication::applicationStateChanged, this,
            [this](Qt::ApplicationState state) {
                if (state != Qt::ApplicationActive)
                    saveEeprom();
            });
}

MobileEmulator::~MobileEmulator() {
    saveEeprom();
}

bool MobileEmulator::saveEeprom() {
    if (m_core.isLoaded() && m_core.eepromDirty() && !m_core.saveEeprom())
        return false;
    m_saveFailureShown = false; // warn again about the next failure
    return true;
}

bool MobileEmulator::prepareToLoad() {
    // A download finishing later must not count as asking a second time.
    cancelDownload();
    if (saveEeprom() || m_saveFailureShown)
        return true;
    m_saveFailureShown = true;
    setStatus(QStringLiteral("Unable to save the EEPROM. Open the ROM again to discard it."));
    return false;
}

void MobileEmulator::paint(QPainter *painter) {
    painter->fillRect(boundingRect(), Qt::black);
    QImage frameCopy;
    {
        QMutexLocker locker(&m_frameMutex);
        frameCopy = m_frontFrame;
    }
    if (!frameCopy.isNull()) {
        painter->setRenderHint(QPainter::SmoothPixmapTransform, false);
        painter->drawImage(boundingRect(), frameCopy);
    }
}

void MobileEmulator::loadRom(const QUrl &url) {
    if (url.isLocalFile()) {
        loadPath(url.toLocalFile());
        return;
    }
    if (url.scheme() != QStringLiteral("content")) {
        setStatus(QStringLiteral("Choose a local .hex, .arduboy, or .elf file"));
        return;
    }

    // Android's file picker returns content:// URIs. Only Qt can read those, and
    // no EEPROM file can be put next to them, so work on a private copy.
    const QString uri = url.toString(QUrl::FullyEncoded);
    QFile source(uri);
    if (!source.open(QIODevice::ReadOnly)) {
        setStatus(QStringLiteral("Unable to read the selected file"));
        return;
    }
    const QByteArray rom = source.read(kMaximumPickedRomBytes + 1);
    if (rom.isEmpty() || rom.size() > kMaximumPickedRomBytes) {
        setStatus(QStringLiteral("The selected file is empty or too large"));
        return;
    }
    QString name = QFileInfo(uri).fileName(); // the provider's display name
    name = QFileInfo(name.replace(QLatin1Char('/'), QLatin1Char('_'))).completeBaseName();
    loadCopy(name.isEmpty() ? QStringLiteral("rom") : name, rom);
}

void MobileEmulator::loadCopy(const QString &name, const QByteArray &rom) {
    // Checked before the running game's own copy may be replaced or removed.
    if (!prepareToLoad())
        return;
    // The EEPROM file is stored beside the copy, so this must be neither a cache
    // directory nor a name that changes from one load to the next.
    const QString dir = QStandardPaths::writableLocation(QStandardPaths::AppDataLocation)
        + QStringLiteral("/roms");
    if (!QDir().mkpath(dir)) {
        setStatus(QStringLiteral("Unable to create the ROM directory"));
        return;
    }
    const QString path = dir + QLatin1Char('/') + name + romExtension(rom);
    QSaveFile file(path);
    if (!file.open(QIODevice::WriteOnly) || file.write(rom) != rom.size() || !file.commit()) {
        setStatus(QStringLiteral("Unable to save the ROM"));
        return;
    }
    const QString previous = m_romCopyPath;
    m_romCopyPath = path;
    loadPath(path);
    if (!previous.isEmpty() && previous != path)
        QFile::remove(previous); // its .eep file stays
}

void MobileEmulator::loadPath(const QString &path) {
    if (!prepareToLoad())
        return;
    m_saveFailureShown = false;
    if (!m_core.loadFile(path)) {
        setStatus(QStringLiteral("Load failed: %1").arg(m_core.lastError()));
        return;
    }
    {
        QMutexLocker locker(&m_frameMutex);
        m_frontFrame = m_core.frame().copy();
    }
    setStatus(QStringLiteral("Loaded %1").arg(m_core.title()));
    emit loadedChanged();
    update();
}

void MobileEmulator::cancelDownload() {
    if (!m_downloadReply)
        return;
    // abort() may emit finished synchronously. Mark this reply stale first
    // so the finished handler only schedules it for deletion.
    QNetworkReply *reply = m_downloadReply;
    m_downloadReply = nullptr;
    reply->abort();
}

void MobileEmulator::loadRemoteRom(const QUrl &url) {
    QUrl downloadUrl = url;
    if (downloadUrl.scheme().compare(QStringLiteral("arduboy"), Qt::CaseInsensitive) == 0)
        downloadUrl.setScheme(QStringLiteral("https"));

    if (!downloadUrl.isValid() || downloadUrl.scheme() != QStringLiteral("https") ||
        downloadUrl.host().isEmpty()) {
        setStatus(QStringLiteral("The ROM link must use arduboy:// or https://"));
        return;
    }

    cancelDownload();

    setStatus(QStringLiteral("Downloading ROM…"));
    QNetworkRequest request(downloadUrl);
    request.setAttribute(QNetworkRequest::RedirectPolicyAttribute,
                         QNetworkRequest::NoLessSafeRedirectPolicy);
    m_downloadReply = m_network->get(request);
    QNetworkReply *reply = m_downloadReply;

    connect(reply, &QNetworkReply::downloadProgress, this,
            [reply](qint64 received, qint64 total) {
                if (received > kMaximumRemoteRomBytes || total > kMaximumRemoteRomBytes)
                    reply->abort();
            });
    connect(reply, &QNetworkReply::finished, this, [this, reply, downloadUrl] {
        if (reply != m_downloadReply) {
            reply->deleteLater();
            return;
        }
        m_downloadReply = nullptr;

        if (reply->error() != QNetworkReply::NoError) {
            setStatus(QStringLiteral("Download failed: %1").arg(reply->errorString()));
            reply->deleteLater();
            return;
        }

        const QByteArray rom = reply->readAll();
        reply->deleteLater();
        if (rom.isEmpty() || rom.size() > kMaximumRemoteRomBytes) {
            setStatus(QStringLiteral("Downloaded ROM is empty or too large"));
            return;
        }

        // Named after the link, so the same link finds its EEPROM again.
        const QByteArray id = QCryptographicHash::hash(downloadUrl.toEncoded(),
                                                       QCryptographicHash::Sha256).toHex().left(16);
        loadCopy(QStringLiteral("remote-") + QString::fromLatin1(id), rom);
    });
}

void MobileEmulator::setButton(int button, bool pressed) {
    if (button < EmulatorCore::Up || button > EmulatorCore::B)
        return;
    m_core.setButton(static_cast<EmulatorCore::Button>(button), pressed);
}

void MobileEmulator::reset() {
    if (m_core.isLoaded())
        m_core.reset();
}

void MobileEmulator::setStatus(const QString &status) {
    if (m_status == status)
        return;
    m_status = status;
    emit statusChanged();
}

void MobileEmulator::tick() {
    if (!m_core.isLoaded() || !m_pacer.due())
        return;
    m_core.runFrame();
    {
        QMutexLocker locker(&m_frameMutex);
        m_frontFrame = m_core.frame().copy();
    }
    const int pairs = m_core.renderAudio(m_audioSamples, m_audio.sampleRate(), kAudioVolume);
    if (pairs > 0)
        m_audio.writeSamples(m_audioSamples.constData(), pairs);
    update();
}

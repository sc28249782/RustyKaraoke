// oracle/midi_harness.cpp — JSONL harness over the ORIGINAL MidiFile/MidiEvent.
// Reads one JSON op per line on stdin, writes one JSON result line per op.
// Protocol (see ../docs plan M1 Task 3):
//   {"op":"read","file":"...","seekFileChunkID":false}
//   {"op":"timeFromTick","file":"...","tick":N,"bpmSpeed":0}
//   {"op":"tickFromTime","file":"...","time_s":<double>,"bpmSpeed":0}
//   {"op":"tickFromTimeMs","file":"...","time_ms":N,"bpmSpeed":0}
//   {"op":"beatFromTick","file":"...","tick":N}
//   {"op":"tickFromBeat","file":"...","beat":<double>}
//   {"op":"tickFromBar","file":"...","bar":N}
//   {"op":"barFromTick","file":"...","tick":N}
//   {"op":"barCount","file":"..."}
//   {"op":"firstBpm","file":"..."}
// Float results are emitted as IEEE-754 f32 bit patterns ("0x…") so the Rust
// port can be compared bit-exactly (compiled with -ffp-contract=off).

#include "MidiFile.h"
#include "MidiHelper.h"

#include <QTextCodec>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonArray>
#include <QByteArray>
#include <QString>
#include <cstdio>
#include <cstring>
#include <cstdint>
#include <string>
#include <iostream>

static QByteArray b64Bytes(const QByteArray &a) { return a.toBase64(); }
static QByteArray b64Str(const QString &s) { return s.toUtf8().toBase64(); }

static QString hexBits(float f) {
    uint32_t u;
    memcpy(&u, &f, 4);
    return QString::asprintf("0x%08x", u);
}

static QJsonArray eventsToArray(const QVector<MidiEvent *> &evs) {
    QJsonArray arr;
    for (MidiEvent *e : evs) {
        QJsonObject o;
        o["tick"]      = (double)e->tick();
        o["delta"]     = (double)e->delta();
        o["track"]     = e->track();
        o["channel"]   = e->channel();
        o["d1"]        = e->data1();
        o["d2"]        = e->data2();
        o["type"]      = (int)e->eventType();
        o["meta"]      = (int)e->metaEventType();
        o["data_b64"]  = QString::fromLatin1(b64Bytes(e->data()));
        arr.append(o);
    }
    return arr;
}

static MidiFile *loadFile(const QString &file) {
    MidiFile *f = new MidiFile();
    if (!f->read(file, false)) {
        delete f;
        return nullptr;
    }
    return f;
}

static QJsonObject doRead(const QJsonObject &op) {
    QJsonObject out;
    QString file = op["file"].toString();
    bool seek = op["seekFileChunkID"].toBool(false);
    MidiFile *f = new MidiFile();
    if (!f->read(file, seek)) {
        delete f;
        out["ok"] = false;
        return out;
    }
    out["ok"]         = true;
    out["format"]     = f->formatType();
    out["tracks"]     = f->numberOfTracks();
    out["resolution"] = f->resorution();
    out["division"]   = (int)f->divisionType();
    out["lyrics_b64"] = QString::fromLatin1(b64Str(f->lyrics()));
    QJsonArray cursor;
    for (long t : f->lyricsCursor())
        cursor.append((double)t);
    out["cursor"] = cursor;
    QJsonObject counts;
    counts["all"]       = f->events().size();
    counts["tempo"]     = f->tempoEvents().size();
    counts["lyrics"]    = f->lyricsEvents().size();
    counts["controller"]        = f->controllerEvents().size();
    counts["program"]           = f->programChangeEvents().size();
    counts["timesig"]           = f->timeSignatureEvents().size();
    out["counts"] = counts;
    out["events_b64"] = QString::fromLatin1(
        b64Bytes(QJsonDocument(eventsToArray(f->events())).toJson(QJsonDocument::Compact)));
    delete f;
    return out;
}

static QJsonObject doTimeFromTick(const QJsonObject &op) {
    QJsonObject out;
    MidiFile *f = loadFile(op["file"].toString());
    if (!f) { out["ok"] = false; return out; }
    uint32_t tick = (uint32_t)op["tick"].toDouble();
    int speed = op["bpmSpeed"].toInt(0);
    out["time_hexbits"] = hexBits(f->timeFromTick(tick, speed));
    delete f;
    return out;
}

static QJsonObject doTickFromTime(const QJsonObject &op) {
    QJsonObject out;
    MidiFile *f = loadFile(op["file"].toString());
    if (!f) { out["ok"] = false; return out; }
    float t = (float)op["time_s"].toDouble();
    int speed = op["bpmSpeed"].toInt(0);
    out["tick"] = (double)f->tickFromTime(t, speed);
    delete f;
    return out;
}

static QJsonObject doTickFromTimeMs(const QJsonObject &op) {
    QJsonObject out;
    MidiFile *f = loadFile(op["file"].toString());
    if (!f) { out["ok"] = false; return out; }
    long ms = (long)op["time_ms"].toDouble();
    int speed = op["bpmSpeed"].toInt(0);
    out["tick"] = (double)f->tickFromTimeMs(ms, speed);
    delete f;
    return out;
}

static QJsonObject doBeatFromTick(const QJsonObject &op) {
    QJsonObject out;
    MidiFile *f = loadFile(op["file"].toString());
    if (!f) { out["ok"] = false; return out; }
    out["beat_hexbits"] = hexBits(f->beatFromTick((uint32_t)op["tick"].toDouble()));
    delete f;
    return out;
}

static QJsonObject doTickFromBeat(const QJsonObject &op) {
    QJsonObject out;
    MidiFile *f = loadFile(op["file"].toString());
    if (!f) { out["ok"] = false; return out; }
    float b = (float)op["beat"].toDouble();
    out["tick"] = (double)f->tickFromBeat(b);
    delete f;
    return out;
}

static QJsonObject doTickFromBar(const QJsonObject &op) {
    QJsonObject out;
    MidiFile *f = loadFile(op["file"].toString());
    if (!f) { out["ok"] = false; return out; }
    if (f->events().isEmpty()) { out["error"] = "no-events"; delete f; return out; }
    out["tick"] = (double)f->tickFromBar(op["bar"].toInt());
    delete f;
    return out;
}

static QJsonObject doBarFromTick(const QJsonObject &op) {
    QJsonObject out;
    MidiFile *f = loadFile(op["file"].toString());
    if (!f) { out["ok"] = false; return out; }
    if (f->events().isEmpty()) { out["error"] = "no-events"; delete f; return out; }
    out["bar"] = f->barFromTick((uint32_t)op["tick"].toDouble());
    delete f;
    return out;
}

static QJsonObject doBarCount(const QJsonObject &op) {
    QJsonObject out;
    MidiFile *f = loadFile(op["file"].toString());
    if (!f) { out["ok"] = false; return out; }
    if (f->events().isEmpty()) { out["error"] = "no-events"; delete f; return out; }
    out["bars"] = f->barCount();
    delete f;
    return out;
}

static QJsonObject doFirstBpm(const QJsonObject &op) {
    QJsonObject out;
    out["bpm"] = MidiFile::firstBpm(op["file"].toString());
    return out;
}

int main(int argc, char **argv)
{
    // Pin the locale codec so QString::fromLocal8Bit behaves like Thai Windows
    // (CP874/TIS-620) regardless of the system this harness runs on.
    QTextCodec::setCodecForLocale(QTextCodec::codecForName("TIS-620"));

    std::string line;
    while (std::getline(std::cin, line)) {
        if (QString::fromStdString(line).trimmed().isEmpty()) continue;
        QJsonDocument doc = QJsonDocument::fromJson(QByteArray::fromStdString(line));
        if (!doc.isObject()) { printf("{\"error\":\"bad-json\"}\n"); continue; }
        QJsonObject op = doc.object();
        QString kind = op["op"].toString();
        QJsonObject out;
        if (kind == "read")                out = doRead(op);
        else if (kind == "timeFromTick")   out = doTimeFromTick(op);
        else if (kind == "tickFromTime")   out = doTickFromTime(op);
        else if (kind == "tickFromTimeMs") out = doTickFromTimeMs(op);
        else if (kind == "beatFromTick")   out = doBeatFromTick(op);
        else if (kind == "tickFromBeat")   out = doTickFromBeat(op);
        else if (kind == "tickFromBar")    out = doTickFromBar(op);
        else if (kind == "barFromTick")    out = doBarFromTick(op);
        else if (kind == "barCount")       out = doBarCount(op);
        else if (kind == "firstBpm")       out = doFirstBpm(op);
        else out["error"] = "unknown-op";
        printf("%s\n", QJsonDocument(out).toJson(QJsonDocument::Compact).constData());
        fflush(stdout);
    }
    return 0;
}

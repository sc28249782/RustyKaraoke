// oracle/song_harness.cpp — JSONL harness over the ORIGINAL Utils/Song/SongDatabase.
// Same protocol style as midi_harness. Sessions: each "newSession" binds
// Config::DATABASE_FILE_PATH/DATABASE_DIR_PATH to a temp sqlite file and
// constructs SongDatabase (schema auto-created when the file is absent, as the
// original does). Stateful ops (search/next/prev) reuse the session instance.
//
// Ops:
//   {"op":"readCurFile","file":...,"resolution":N}      -> {"cursor":[...]}
//   {"op":"readCurData","data_b64":...,"resolution":N}  -> {"cursor":[...]}
//   {"op":"readLyrics","file":...}                      -> {"lyrics_b64":...}
//   {"op":"getCurFilePath","mid":...}                   -> {"path":...}
//   {"op":"getLyrFilePath","mid":...}                   -> {"path":...}
//   {"op":"isNCNPath","dir":...}                        -> {"ok":bool}
//   {"op":"newSession","id":...,"db":...}               -> {"ok":true}
//   {"op":"insertNCN","session":...,"ncnPath":...,"songId":...,"mid":...}
//                                                       -> {"inserted":bool,"rows":[...]}
//   {"op":"insertKAR","session":...,"karPath":...,"songId":...,"karFilePath":...,"fileName":...}
//                                                       -> {"inserted":bool,"rows":[...]}
//   {"op":"search","session":...,"type":0-3,"text":...} -> {"searchType":int,"row":...|null}
//   {"op":"searchNext","session":...}                   -> {"searchType":int,"row":...|null}
//   {"op":"searchPrev","session":...}                   -> {"searchType":int,"row":...|null}
//   {"op":"nextType","session":...,"text":...}          -> {"searchType":int,"row":...|null}

#include "Utils.h"
#include "Song.h"
#include "SongDatabase.h"
#include "Config.h"

#include <QTextCodec>
#include <QSqlQuery>
#include <QSqlRecord>
#include <QJsonDocument>
#include <QJsonObject>
#include <QJsonArray>
#include <QByteArray>
#include <QDir>
#include <QFileInfo>
#include <QMap>
#include <QString>
#include <cstdio>
#include <cstring>
#include <iostream>
#include <memory>
#include <string>

static QString b64(const QByteArray &a) { return QString::fromLatin1(a.toBase64()); }
static QString b64s(const QString &s) { return QString::fromLatin1(s.toUtf8().toBase64()); }

struct Session {
    QString dbPath;
    std::unique_ptr<SongDatabase> db;
};

static QMap<QString, Session *> g_sessions;

// The original binds its own Config::DATABASE_FILE_PATH static; point it at the
// session's temp file before construction so schema/driver behave identically.
static SongDatabase *sessionDb(const QString &id, const QString &dbPath) {
    if (g_sessions.contains(id))
        return g_sessions[id]->db.get();
    Config::DATABASE_DIR_PATH = QFileInfo(dbPath).absolutePath();
    Config::DATABASE_FILE_PATH = dbPath;
    Session *s = new Session;
    s->dbPath = dbPath;
    s->db = std::make_unique<SongDatabase>();
    g_sessions[id] = s;
    return s->db.get();
}

static QJsonArray dumpSongs(SongDatabase *sdb) {
    QJsonArray rows;
    QSqlQuery q(*sdb->database());
    q.exec("SELECT id,name,artist,keyname,tempo,songtype,lyrics,path FROM songs");
    while (q.next()) {
        QJsonObject o;
        o["id"]       = b64s(q.value(0).toString());
        o["name"]     = b64s(q.value(1).toString());
        o["artist"]   = b64s(q.value(2).toString());
        o["keyname"]  = b64s(q.value(3).toString());
        o["tempo"]    = q.value(4).toInt();
        o["songtype"] = b64s(q.value(5).toString());
        o["lyrics"]   = b64s(q.value(6).toString());
        o["path"]     = b64s(q.value(7).toString());
        rows.append(o);
    }
    return rows;
}

static QJsonObject rowToJsonObject(Song *s) {
    QJsonObject o;
    o["id"]       = b64s(s->id());
    o["name"]     = b64s(s->name());
    o["artist"]   = b64s(s->artist());
    o["keyname"]  = b64s(s->key());
    o["tempo"]    = s->tempo();
    o["songtype"] = b64s(s->songType());
    o["lyrics"]   = b64s(s->lyrics());
    o["path"]     = b64s(s->path());
    return o;
}

static QJsonObject doReadCurFile(const QJsonObject &op) {
    QJsonObject out;
    QJsonArray arr;
    QVector<long> curs = Utils::readCurFile(op["file"].toString(),
                                            (uint32_t)op["resolution"].toDouble());
    for (long c : curs) arr.append((double)c);
    out["cursor"] = arr;
    return out;
}

static QJsonObject doReadCurData(const QJsonObject &op) {
    QJsonObject out;
    QByteArray data = QByteArray::fromBase64(op["data_b64"].toString().toLatin1());
    QJsonArray arr;
    QVector<long> curs = Utils::readCurFile(data, (uint32_t)op["resolution"].toDouble());
    for (long c : curs) arr.append((double)c);
    out["cursor"] = arr;
    return out;
}

static QJsonObject doReadLyrics(const QJsonObject &op) {
    QJsonObject out;
    out["lyrics_b64"] = b64s(Utils::readLyrics(op["file"].toString()));
    return out;
}

static QJsonObject doGetCurFilePath(const QJsonObject &op) {
    QJsonObject out;
    out["path"] = SongDatabase::getCurFilePath(op["mid"].toString());
    return out;
}

static QJsonObject doGetLyrFilePath(const QJsonObject &op) {
    QJsonObject out;
    out["path"] = SongDatabase::getLyrFilePath(op["mid"].toString());
    return out;
}

static QJsonObject doIsNcnPath(const QJsonObject &op) {
    QJsonObject out;
    out["ok"] = SongDatabase::isNCNPath(op["dir"].toString());
    return out;
}

static QJsonObject doNewSession(const QJsonObject &op) {
    QJsonObject out;
    sessionDb(op["id"].toString(), op["db"].toString());
    out["ok"] = true;
    return out;
}

static QJsonObject doInsertNcn(const QJsonObject &op) {
    QJsonObject out;
    SongDatabase *sdb = sessionDb(op["session"].toString(), QString());
    sdb->setNcnPath(op["ncnPath"].toString());
    bool ok = sdb->insertNCN(op["ncnPath"].toString(), op["songId"].toString(),
                             op["mid"].toString());
    out["inserted"] = ok;
    out["rows"] = dumpSongs(sdb);
    return out;
}

static QJsonObject doInsertKar(const QJsonObject &op) {
    QJsonObject out;
    SongDatabase *sdb = sessionDb(op["session"].toString(), QString());
    sdb->setKarPath(op["karPath"].toString());
    bool ok = sdb->insertKAR(op["karPath"].toString(), op["songId"].toString(),
                             op["karFilePath"].toString(), op["fileName"].toString());
    out["inserted"] = ok;
    out["rows"] = dumpSongs(sdb);
    return out;
}

static QJsonObject resultWithState(Song *s) {
    QJsonObject out;
    out["row"] = s == nullptr ? QJsonValue() : QJsonValue(rowToJsonObject(s));
    return out;
}

static QJsonObject doSearch(const QJsonObject &op) {
    SongDatabase *sdb = sessionDb(op["session"].toString(), QString());
    sdb->setSearchType((SearchType)op["type"].toInt());
    return resultWithState(sdb->search(op["text"].toString()));
}

static QJsonObject doSearchNext(const QJsonObject &op) {
    SongDatabase *sdb = sessionDb(op["session"].toString(), QString());
    return resultWithState(sdb->searchNext());
}

static QJsonObject doSearchPrev(const QJsonObject &op) {
    SongDatabase *sdb = sessionDb(op["session"].toString(), QString());
    return resultWithState(sdb->searchPrevious());
}

static QJsonObject doNextType(const QJsonObject &op) {
    SongDatabase *sdb = sessionDb(op["session"].toString(), QString());
    return resultWithState(sdb->nextType(op["text"].toString()));
}

int main(int argc, char **argv)
{
    QTextCodec::setCodecForLocale(QTextCodec::codecForName("TIS-620"));

    std::string line;
    while (std::getline(std::cin, line)) {
        if (QString::fromStdString(line).trimmed().isEmpty()) continue;
        QJsonDocument doc = QJsonDocument::fromJson(QByteArray::fromStdString(line));
        if (!doc.isObject()) { printf("{\"error\":\"bad-json\"}\n"); continue; }
        QJsonObject op = doc.object();
        QString kind = op["op"].toString();
        QJsonObject out;
        if (kind == "readCurFile")     out = doReadCurFile(op);
        else if (kind == "readCurData") out = doReadCurData(op);
        else if (kind == "readLyrics")  out = doReadLyrics(op);
        else if (kind == "getCurFilePath") out = doGetCurFilePath(op);
        else if (kind == "getLyrFilePath") out = doGetLyrFilePath(op);
        else if (kind == "isNCNPath")   out = doIsNcnPath(op);
        else if (kind == "newSession")  out = doNewSession(op);
        else if (kind == "insertNCN")   out = doInsertNcn(op);
        else if (kind == "insertKAR")   out = doInsertKar(op);
        else if (kind == "search")      out = doSearch(op);
        else if (kind == "searchNext")  out = doSearchNext(op);
        else if (kind == "searchPrev")  out = doSearchPrev(op);
        else if (kind == "nextType")    out = doNextType(op);
        else out["error"] = "unknown-op";
        printf("%s\n", QJsonDocument(out).toJson(QJsonDocument::Compact).constData());
        fflush(stdout);
    }
    // Clean sessions in order (dtor closes dbs).
    qDeleteAll(g_sessions);
    return 0;
}

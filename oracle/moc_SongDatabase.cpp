/****************************************************************************
** Meta object code from reading C++ file 'SongDatabase.h'
**
** Created by: The Qt Meta Object Compiler version 67 (Qt 5.15.18)
**
** WARNING! All changes made in this file will be lost!
*****************************************************************************/

#include <memory>
#include "../../handykaraoke-original/SongDatabase.h"
#include <QtCore/qbytearray.h>
#include <QtCore/qmetatype.h>
#if !defined(Q_MOC_OUTPUT_REVISION)
#error "The header file 'SongDatabase.h' doesn't include <QObject>."
#elif Q_MOC_OUTPUT_REVISION != 67
#error "This file was generated using the moc from 5.15.18. It"
#error "cannot be used with the include files from this version of Qt."
#error "(The moc has changed too much.)"
#endif

QT_BEGIN_MOC_NAMESPACE
QT_WARNING_PUSH
QT_WARNING_DISABLE_DEPRECATED
struct qt_meta_stringdata_SongDatabase_t {
    QByteArrayData data[27];
    char stringdata0[272];
};
#define QT_MOC_LITERAL(idx, ofs, len) \
    Q_STATIC_BYTE_ARRAY_DATA_HEADER_INITIALIZER_WITH_OFFSET(len, \
    qptrdiff(offsetof(qt_meta_stringdata_SongDatabase_t, stringdata0) + ofs \
        - idx * sizeof(QByteArrayData)) \
    )
static const qt_meta_stringdata_SongDatabase_t qt_meta_stringdata_SongDatabase = {
    {
QT_MOC_LITERAL(0, 0, 12), // "SongDatabase"
QT_MOC_LITERAL(1, 13, 18), // "updateCountChanged"
QT_MOC_LITERAL(2, 32, 0), // ""
QT_MOC_LITERAL(3, 33, 1), // "c"
QT_MOC_LITERAL(4, 35, 21), // "updatePositionChanged"
QT_MOC_LITERAL(5, 57, 1), // "p"
QT_MOC_LITERAL(6, 59, 21), // "updateSongNameChanged"
QT_MOC_LITERAL(7, 81, 1), // "n"
QT_MOC_LITERAL(8, 83, 9), // "insertNCN"
QT_MOC_LITERAL(9, 93, 7), // "ncnPath"
QT_MOC_LITERAL(10, 101, 6), // "songId"
QT_MOC_LITERAL(11, 108, 11), // "midFilePath"
QT_MOC_LITERAL(12, 120, 9), // "insertKAR"
QT_MOC_LITERAL(13, 130, 7), // "karPath"
QT_MOC_LITERAL(14, 138, 11), // "karFilePath"
QT_MOC_LITERAL(15, 150, 8), // "fileName"
QT_MOC_LITERAL(16, 159, 13), // "setSearchType"
QT_MOC_LITERAL(17, 173, 10), // "SearchType"
QT_MOC_LITERAL(18, 184, 1), // "t"
QT_MOC_LITERAL(19, 186, 8), // "nextType"
QT_MOC_LITERAL(20, 195, 5), // "Song*"
QT_MOC_LITERAL(21, 201, 1), // "s"
QT_MOC_LITERAL(22, 203, 6), // "search"
QT_MOC_LITERAL(23, 210, 10), // "searchNext"
QT_MOC_LITERAL(24, 221, 14), // "searchPrevious"
QT_MOC_LITERAL(25, 236, 17), // "removeCurrentSong"
QT_MOC_LITERAL(26, 254, 17) // "removeFromStorage"

    },
    "SongDatabase\0updateCountChanged\0\0c\0"
    "updatePositionChanged\0p\0updateSongNameChanged\0"
    "n\0insertNCN\0ncnPath\0songId\0midFilePath\0"
    "insertKAR\0karPath\0karFilePath\0fileName\0"
    "setSearchType\0SearchType\0t\0nextType\0"
    "Song*\0s\0search\0searchNext\0searchPrevious\0"
    "removeCurrentSong\0removeFromStorage"
};
#undef QT_MOC_LITERAL

static const uint qt_meta_data_SongDatabase[] = {

 // content:
       8,       // revision
       0,       // classname
       0,    0, // classinfo
      12,   14, // methods
       0,    0, // properties
       0,    0, // enums/sets
       0,    0, // constructors
       0,       // flags
       3,       // signalCount

 // signals: name, argc, parameters, tag, flags
       1,    1,   74,    2, 0x06 /* Public */,
       4,    1,   77,    2, 0x06 /* Public */,
       6,    1,   80,    2, 0x06 /* Public */,

 // slots: name, argc, parameters, tag, flags
       8,    3,   83,    2, 0x0a /* Public */,
      12,    4,   90,    2, 0x0a /* Public */,
      16,    1,   99,    2, 0x0a /* Public */,
      19,    1,  102,    2, 0x0a /* Public */,
      22,    1,  105,    2, 0x0a /* Public */,
      23,    0,  108,    2, 0x0a /* Public */,
      24,    0,  109,    2, 0x0a /* Public */,
      25,    1,  110,    2, 0x0a /* Public */,
      25,    0,  113,    2, 0x2a /* Public | MethodCloned */,

 // signals: parameters
    QMetaType::Void, QMetaType::Int,    3,
    QMetaType::Void, QMetaType::Int,    5,
    QMetaType::Void, QMetaType::QString,    7,

 // slots: parameters
    QMetaType::Bool, QMetaType::QString, QMetaType::QString, QMetaType::QString,    9,   10,   11,
    QMetaType::Bool, QMetaType::QString, QMetaType::QString, QMetaType::QString, QMetaType::QString,   13,   10,   14,   15,
    QMetaType::Void, 0x80000000 | 17,   18,
    0x80000000 | 20, QMetaType::QString,   21,
    0x80000000 | 20, QMetaType::QString,   21,
    0x80000000 | 20,
    0x80000000 | 20,
    QMetaType::Bool, QMetaType::Bool,   26,
    QMetaType::Bool,

       0        // eod
};

void SongDatabase::qt_static_metacall(QObject *_o, QMetaObject::Call _c, int _id, void **_a)
{
    if (_c == QMetaObject::InvokeMetaMethod) {
        auto *_t = static_cast<SongDatabase *>(_o);
        (void)_t;
        switch (_id) {
        case 0: _t->updateCountChanged((*reinterpret_cast< int(*)>(_a[1]))); break;
        case 1: _t->updatePositionChanged((*reinterpret_cast< int(*)>(_a[1]))); break;
        case 2: _t->updateSongNameChanged((*reinterpret_cast< QString(*)>(_a[1]))); break;
        case 3: { bool _r = _t->insertNCN((*reinterpret_cast< const QString(*)>(_a[1])),(*reinterpret_cast< const QString(*)>(_a[2])),(*reinterpret_cast< const QString(*)>(_a[3])));
            if (_a[0]) *reinterpret_cast< bool*>(_a[0]) = std::move(_r); }  break;
        case 4: { bool _r = _t->insertKAR((*reinterpret_cast< const QString(*)>(_a[1])),(*reinterpret_cast< const QString(*)>(_a[2])),(*reinterpret_cast< const QString(*)>(_a[3])),(*reinterpret_cast< const QString(*)>(_a[4])));
            if (_a[0]) *reinterpret_cast< bool*>(_a[0]) = std::move(_r); }  break;
        case 5: _t->setSearchType((*reinterpret_cast< SearchType(*)>(_a[1]))); break;
        case 6: { Song* _r = _t->nextType((*reinterpret_cast< const QString(*)>(_a[1])));
            if (_a[0]) *reinterpret_cast< Song**>(_a[0]) = std::move(_r); }  break;
        case 7: { Song* _r = _t->search((*reinterpret_cast< const QString(*)>(_a[1])));
            if (_a[0]) *reinterpret_cast< Song**>(_a[0]) = std::move(_r); }  break;
        case 8: { Song* _r = _t->searchNext();
            if (_a[0]) *reinterpret_cast< Song**>(_a[0]) = std::move(_r); }  break;
        case 9: { Song* _r = _t->searchPrevious();
            if (_a[0]) *reinterpret_cast< Song**>(_a[0]) = std::move(_r); }  break;
        case 10: { bool _r = _t->removeCurrentSong((*reinterpret_cast< bool(*)>(_a[1])));
            if (_a[0]) *reinterpret_cast< bool*>(_a[0]) = std::move(_r); }  break;
        case 11: { bool _r = _t->removeCurrentSong();
            if (_a[0]) *reinterpret_cast< bool*>(_a[0]) = std::move(_r); }  break;
        default: ;
        }
    } else if (_c == QMetaObject::IndexOfMethod) {
        int *result = reinterpret_cast<int *>(_a[0]);
        {
            using _t = void (SongDatabase::*)(int );
            if (*reinterpret_cast<_t *>(_a[1]) == static_cast<_t>(&SongDatabase::updateCountChanged)) {
                *result = 0;
                return;
            }
        }
        {
            using _t = void (SongDatabase::*)(int );
            if (*reinterpret_cast<_t *>(_a[1]) == static_cast<_t>(&SongDatabase::updatePositionChanged)) {
                *result = 1;
                return;
            }
        }
        {
            using _t = void (SongDatabase::*)(QString );
            if (*reinterpret_cast<_t *>(_a[1]) == static_cast<_t>(&SongDatabase::updateSongNameChanged)) {
                *result = 2;
                return;
            }
        }
    }
}

QT_INIT_METAOBJECT const QMetaObject SongDatabase::staticMetaObject = { {
    QMetaObject::SuperData::link<QThread::staticMetaObject>(),
    qt_meta_stringdata_SongDatabase.data,
    qt_meta_data_SongDatabase,
    qt_static_metacall,
    nullptr,
    nullptr
} };


const QMetaObject *SongDatabase::metaObject() const
{
    return QObject::d_ptr->metaObject ? QObject::d_ptr->dynamicMetaObject() : &staticMetaObject;
}

void *SongDatabase::qt_metacast(const char *_clname)
{
    if (!_clname) return nullptr;
    if (!strcmp(_clname, qt_meta_stringdata_SongDatabase.stringdata0))
        return static_cast<void*>(this);
    return QThread::qt_metacast(_clname);
}

int SongDatabase::qt_metacall(QMetaObject::Call _c, int _id, void **_a)
{
    _id = QThread::qt_metacall(_c, _id, _a);
    if (_id < 0)
        return _id;
    if (_c == QMetaObject::InvokeMetaMethod) {
        if (_id < 12)
            qt_static_metacall(this, _c, _id, _a);
        _id -= 12;
    } else if (_c == QMetaObject::RegisterMethodArgumentMetaType) {
        if (_id < 12)
            *reinterpret_cast<int*>(_a[0]) = -1;
        _id -= 12;
    }
    return _id;
}

// SIGNAL 0
void SongDatabase::updateCountChanged(int _t1)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))) };
    QMetaObject::activate(this, &staticMetaObject, 0, _a);
}

// SIGNAL 1
void SongDatabase::updatePositionChanged(int _t1)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))) };
    QMetaObject::activate(this, &staticMetaObject, 1, _a);
}

// SIGNAL 2
void SongDatabase::updateSongNameChanged(QString _t1)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))) };
    QMetaObject::activate(this, &staticMetaObject, 2, _a);
}
QT_WARNING_POP
QT_END_MOC_NAMESPACE

// Spike: the ORIGINAL HandyKaraoke-style Qt Widgets app calling our Rust
// backend through cxx. This is the "reuse old GUI first" proof-of-concept:
// MainWindow/LyricsWidget stay in C++, parser/DB come from rusty-core.
#include <QApplication>
#include <QDebug>
#include <QLabel>
#include <QPushButton>
#include <QVBoxLayout>

#include "rusty_bridge/src/lib.rs.h"

int main(int argc, char *argv[]) {
    QApplication app(argc, argv);
    app.setApplicationName("cxx-qt-spike");

    // Paths as they exist in the workspace right now.
    const char *db_path = "/home/somchaip/workspace/rusty-karaoke/Data/Database.db3";
    const char *mid_path = "/home/somchaip/workspace/rusty-karaoke/oracle/fixtures/fmt0_ppq96.mid";

    QLabel *label = new QLabel;
    QPushButton *btn = new QPushButton("ค้นหาจาก Rust backend");

    auto refresh = [label, db_path, mid_path]() {
        qint64 n = ::song_count(db_path);
        qint32 ms = ::midi_duration_ms(mid_path);
        ::rust::String title_rs = ::song_title(db_path, 0);
        QString title = QString::fromUtf8(title_rs.data(), static_cast<qsizetype>(title_rs.size()));
        qDebug() << "[cxx-spike] songs=" << n << " midi_ms=" << ms << " first=" << title;
        label->setText(QString("songs=%1\nmidi=%2 ms\nfirst=%3")
                           .arg(n)
                           .arg(ms)
                           .arg(title));
    };
    QObject::connect(btn, &QPushButton::clicked, refresh);

    QWidget window;
    window.setWindowTitle("RustyKaraoke — cxx reuse spike");
    QVBoxLayout *lay = new QVBoxLayout(&window);
    lay->addWidget(label);
    lay->addWidget(btn);
    window.resize(420, 200);
    refresh();  // call once on startup (works even without clicking)
    window.show();
    return app.exec();
}

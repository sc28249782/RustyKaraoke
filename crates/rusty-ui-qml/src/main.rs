//! M5: Qt Quick (qtbridge-rust) karaoke GUI. QML module name follows the
//! cargo package name `rusty_ui_qml` → `import rusty_ui_qml` in QML.
//!
//! The config path reaches `Player.init()` through
//! `Qt.application.arguments` (set in Main.qml Component.onCompleted).

mod player;
mod songs;

use qtbridge::QApp;

fn main() {
    QApp::new().load_qml(include_bytes!("../qml/Main.qml")).run();
}

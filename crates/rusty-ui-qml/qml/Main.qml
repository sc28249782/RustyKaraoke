import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import rusty_ui_qml

ApplicationWindow {
    id: window
    visible: true
    width: 1024
    height: 700
    title: "RustyKaraoke (Qt Quick)"
    color: "#14161c"

    Component.onCompleted: {
        // Config path: 1st CLI arg (absolute or relative to cwd)
        var arg = Qt.application.arguments.length > 1
                  ? Qt.application.arguments[1] : "rusty-karaoke.json"
        Player.init(arg)
        SongsModel.set_db_path("Data/Database.db3")
        SongsModel.search("")
        searchBox.forceActiveFocus()
    }

    // Progress refresh: GUI-thread slot reading the audio pump snapshot.
    Timer {
        interval: 50
        running: true
        repeat: true
        onTriggered: Player.poll()
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 12
        spacing: 8

        // Lyric canvas (top, karaoke-style): active line with a gold
        // sung-prefix overlay clipped to the sweep width + next line dim.
        // Thai shaping/rendering is Qt's own text engine.
        Item {
            id: lyricArea
            Layout.fillWidth: true
            Layout.preferredHeight: window.height * 0.30

            Text {
                id: line1Base
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: -parent.height * 0.12
                x: 16
                width: parent.width - 32
                font.pixelSize: 34
                font.family: "Kanit"
                color: "#e8eaf2"
                text: Player.line1
                elide: Text.ElideRight
                visible: text.length > 0
            }
            // Gold sung prefix: the same text rendered gold, clipped to the
            // sweep fraction of the line width.
            Item {
                anchors.verticalCenter: line1Base.verticalCenter
                x: line1Base.x
                width: line1Base.width * Player.line1Sweep
                height: line1Base.height
                clip: true
                visible: Player.line1Sweep > 0
                Text {
                    width: line1Base.width
                    font.pixelSize: line1Base.font.pixelSize
                    font.family: "Kanit"
                    color: "#ffd65a"
                    text: Player.line1
                    elide: Text.ElideRight
                }
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: parent.height * 0.14
                x: 16
                width: parent.width - 32
                font.pixelSize: 30
                font.family: "Kanit"
                color: "#969eaf"
                text: Player.line2
                elide: Text.ElideRight
                visible: text.length > 0
            }
        }

        // Transport row
        RowLayout {
            spacing: 6
            Button {
                text: Player.playing ? "⏸ พัก" : "▶ เล่น"
                onClicked: Player.pause_resume()
            }
            Button { text: "-5s"; onClicked: Player.seek_seconds(Player.positionSec - 5) }
            Button { text: "+5s"; onClicked: Player.seek_seconds(Player.positionSec + 5) }
            Button { text: "bpm-"; onClicked: Player.bpm_by(-5) }
            Button { text: "bpm+"; onClicked: Player.bpm_by(5) }
            Button { text: "ทรานสโพส -"; onClicked: Player.transpose_by(-1) }
            Button { text: "ทรานสโพส +"; onClicked: Player.transpose_by(1) }
            Button { text: "ปิดเพลง"; onClicked: Player.stop() }
            Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignRight
                color: "#c8cad4"
                font.family: "Kanit"
                text: {
                    function mm(s) {
                        s = Math.max(0, Math.floor(s))
                        return Math.floor(s / 60) + ":" + ("0" + (s % 60)).slice(-2)
                    }
                    var s = mm(Player.positionSec) + " / " + mm(Player.totalSec)
                        + "  ·  bpm " + (Player.bpmSpeed >= 0 ? "+" : "") + Player.bpmSpeed
                        + (Player.status.length ? "  ·  " + Player.status : "")
                    return s
                }
            }
        }

        // Progress bar
        ProgressBar {
            Layout.fillWidth: true
            from: 0
            to: Player.totalSec > 0 ? Player.totalSec : 1
            value: Player.positionSec
        }

        // Search box (incremental search; never list the whole 95k)
        TextField {
            id: searchBox
            Layout.fillWidth: true
            placeholderText: "ค้นหาเพลง/ศิลปิน แล้วเลือกจากรายการ"
            font.family: "Kanit"
            onTextChanged: SongsModel.search(text)
            // Enter starts the first match (keyboard-only path; also the
            // automated-test path — synthetic clicks are unreliable here).
            onAccepted: {
                var item = songsList.itemAtIndex(0)
                if (item) {
                    songsList.currentIndex = 0
                    Player.play_row(item._1)
                }
            }
        }
        Label {
            Layout.fillWidth: true
            horizontalAlignment: Text.AlignRight
            color: "#8a8f9c"
            font.pixelSize: 12
            text: SongsModel.matchCount > 0
                  ? ("พบ " + SongsModel.matchCount + " เพลง"
                     + (SongsModel.matchCount > songsList.count
                        ? " (แสดง " + songsList.count + " แถวแรก)" : ""))
                  : ""
        }

        // Song list
        ListView {
            id: songsList
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: SongsModel
            delegate: ItemDelegate {
                id: rowDelegate
                width: songsList.width
                // A delegate that declares required properties loses the
                // implicit `index` context property — it must be required
                // too, or onClicked throws "index is not defined" and the
                // row neither highlights nor plays (owner report).
                required property int index
                required property string _0
                required property int _1
                contentItem: Text {
                    text: rowDelegate._0
                    font.family: "Kanit"
                    font.pixelSize: 16
                    color: rowDelegate.highlighted ? "#ffd65a" : "#e8eaf2"
                    elide: Text.ElideRight
                    verticalAlignment: Text.AlignVCenter
                }
                highlighted: ListView.isCurrentItem
                onClicked: {
                    songsList.currentIndex = index
                    Player.play_row(rowDelegate._1)
                }
            }
            ScrollBar.vertical: ScrollBar {}
        }
    }
}

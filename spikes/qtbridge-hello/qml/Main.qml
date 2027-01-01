import QtQuick
import QtQuick.Controls
import qtbridge_spike

ApplicationWindow {
    visible: true
    width: 400
    height: 240
    title: qsTr("qtbridge-rust spike")
    Component.onCompleted: Backend.say_hello()
    Button {
        anchors.centerIn: parent
        text: "Hello World!"
        onClicked: Backend.say_hello()
    }
}

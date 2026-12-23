// The name of every display on that display, for a few seconds. Hyprland's own notifications
// are only on the display in use. atmosd writes this file and starts it with Quickshell.
import QtQuick
import Quickshell
import Quickshell.Wayland

ShellRoot {
    id: root

    // What each display is called, by where it is plugged in.
    readonly property var titles: JSON.parse(Quickshell.env("ATMOS_DISPLAYS") || "{}")
    readonly property color back: Quickshell.env("ATMOS_BACKGROUND") || "#1a1b26"
    readonly property color front: Quickshell.env("ATMOS_FOREGROUND") || "#ffffff"

    Timer {
        running: true
        interval: 4000
        onTriggered: Qt.quit()
    }

    Variants {
        model: Quickshell.screens

        PanelWindow {
            id: panel
            required property var modelData

            screen: modelData
            implicitWidth: card.width
            implicitHeight: card.height
            color: "transparent"
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "atmos-identify"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            // Clicks go to what is below.
            mask: Region {}

            Rectangle {
                id: card
                width: Math.min(words.implicitWidth + 96, panel.modelData.width - 48)
                height: words.implicitHeight + 64
                radius: 20
                color: root.back
                border.width: 1
                border.color: Qt.alpha(root.front, 0.2)

                Column {
                    id: words
                    anchors.centerIn: parent
                    spacing: 8

                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        text: root.titles[panel.modelData.name] || panel.modelData.name
                        textFormat: Text.PlainText
                        color: root.front
                        font.pixelSize: 44
                        font.weight: Font.DemiBold
                    }
                    Text {
                        anchors.horizontalCenter: parent.horizontalCenter
                        visible: !!root.titles[panel.modelData.name]
                        text: panel.modelData.name
                        textFormat: Text.PlainText
                        color: Qt.alpha(root.front, 0.75)
                        font.pixelSize: 22
                    }
                }
            }
        }
    }
}

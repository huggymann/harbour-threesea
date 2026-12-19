// SPDX-License-Identifier: GPL-3.0-only
import QtQuick 2.6
import Sailfish.Silica 1.0

// Phase 0: the app's name; Phase 3 makes this the now-playing cover with controls.
CoverBackground {
    Label {
        anchors.centerIn: parent
        //% "Spotime"
        text: qsTrId("spotime-app_name")
        font.pixelSize: Theme.fontSizeExtraLarge
        color: Theme.highlightColor
    }
}

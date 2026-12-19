// SPDX-License-Identifier: GPL-3.0-only
import QtQuick 2.6
import Sailfish.Silica 1.0

// Phase 0: what the core answers about itself. Phase 1 makes this the login page and moves the
// version to About.
Page {
    id: page

    Column {
        id: header
        width: parent.width
        anchors.verticalCenter: parent.verticalCenter
        spacing: Theme.paddingLarge

        Label {
            x: Theme.horizontalPageMargin
            width: parent.width - 2 * x
            //% "Spotime"
            text: qsTrId("spotime-app_name")
            font.pixelSize: Theme.fontSizeExtraLarge
            color: Theme.highlightColor
            horizontalAlignment: Text.AlignHCenter
        }

        Label {
            x: Theme.horizontalPageMargin
            width: parent.width - 2 * x
            //% "An unofficial Spotify client, made with AI. Not affiliated with Spotify."
            text: qsTrId("spotime-startup-disclaimer")
            font.pixelSize: Theme.fontSizeSmall
            color: Theme.secondaryHighlightColor
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
        }

        Item { width: 1; height: Theme.paddingLarge }

        Label {
            x: Theme.horizontalPageMargin
            width: parent.width - 2 * x
            text: backend.state === "ready"
                  //% "Core %1, running"
                  ? qsTrId("spotime-startup-core_ready").arg(backend.coreVersion)
                  : backend.state === "error"
                    //% "The core could not start."
                    ? qsTrId("spotime-startup-core_failed")
                    //% "Starting…"
                    : qsTrId("spotime-startup-starting")
            font.pixelSize: Theme.fontSizeMedium
            color: backend.state === "error" ? Theme.secondaryColor : Theme.primaryColor
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
        }

        Label {
            x: Theme.horizontalPageMargin
            width: parent.width - 2 * x
            visible: backend.state === "error"
            //% "What went wrong: %1"
            text: qsTrId("spotime-startup-error").arg(backend.errorText)
            font.pixelSize: Theme.fontSizeSmall
            color: Theme.secondaryColor
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
        }

        Button {
            anchors.horizontalCenter: parent.horizontalCenter
            visible: backend.state === "error"
            //% "Try again"
            text: qsTrId("spotime-startup-try_again")
            onClicked: backend.retryStart()
        }
    }

    Label {
        anchors {
            bottom: parent.bottom
            bottomMargin: Theme.paddingLarge
            horizontalCenter: parent.horizontalCenter
        }
        //% "Premium is needed for playback; free accounts browse and control other devices."
        text: qsTrId("spotime-startup-premium_note")
        font.pixelSize: Theme.fontSizeExtraSmall
        color: Theme.secondaryColor
        wrapMode: Text.Wrap
        width: parent.width - 2 * Theme.horizontalPageMargin
        horizontalAlignment: Text.AlignHCenter
    }
}

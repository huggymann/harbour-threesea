// SPDX-License-Identifier: AGPL-3.0-only
import QtQuick 2.6
import Sailfish.Silica 1.0
import "../components"
import "../components/Errors.js" as Errors
import "../components/Format.js" as Fmt

// Threesea D's setup (ADR 0042): it has no ID of its own and is linked to the main app, like
// Threema for Desktop. The main app scans this code, both show the same emojis, the user confirms
// them there, and the main app's data comes over.
Page {
    id: page
    objectName: "linkSetup"
    allowedOrientations: Orientation.All

    // starting, code, verify, failed
    property string step: "starting"
    property var code: ({ size: 0, bits: "" })
    property var emojis: []
    property string errorText
    // A newer attempt's answers only: an older one's arrive after it was given up.
    property int attempt: 0

    function start() {
        var mine = ++attempt
        step = "starting"
        errorText = ""
        emojis = []
        backend.call("joinStart", {}, function(ok, result, kind, message) {
            if (mine !== attempt) return
            if (!ok) return fail(kind, message)
            page.code = result
            step = "code"
            backend.call("joinWait", {}, function(ok, result, kind, message) {
                if (mine !== attempt) return
                if (!ok) return fail(kind, message)
                page.emojis = result.emojis
                step = "verify"
                backend.call("joinReceive", {}, function(ok, result, kind, message) {
                    if (mine !== attempt) return
                    if (!ok) return fail(kind, message)
                    // The app is ready: the chats come.
                    backend.refresh()
                })
            })
        })
    }

    function fail(kind, message) {
        errorText = Errors.text(kind, message)
        step = "failed"
    }

    Component.onCompleted: start()
    Component.onDestruction: if (step !== "failed") backend.call("joinCancel", {})

    SilicaFlickable {
        anchors.fill: parent
        contentHeight: column.height + Theme.paddingLarge

        Column {
            id: column
            width: parent.width
            spacing: Theme.paddingLarge

            PageHeader {
                id: header
                //% "Link to your Threema app"
                title: qsTrId("threesea-he-link-setup")
            }

            InfoLabel {
                visible: page.step === "starting" || page.step === "code"
                //% "Threesail D works beside the Threema app you already use, with the same ID and chats, like Threema for Desktop. In that app, open Settings → Linked devices, tap Link device and scan this code."
                text: qsTrId("threesea-la-link-setup-intro")
            }

            QrCodeView {
                anchors.horizontalCenter: parent.horizontalCenter
                visible: page.step === "code"
                width: Math.min(page.width - 2 * Theme.horizontalPageMargin,
                                page.height - header.height - 2 * column.spacing)
                code: page.code
            }

            Label {
                x: Theme.horizontalPageMargin
                width: parent.width - 2 * Theme.horizontalPageMargin
                visible: page.step === "verify"
                wrapMode: Text.Wrap
                color: Theme.highlightColor
                //% "Check that your Threema app shows these emojis and confirm them there. Keep Threesail D open until your chats are here."
                text: qsTrId("threesea-la-link-setup-verify")
            }

            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                visible: page.step === "verify"
                spacing: Theme.paddingLarge * 2
                Repeater {
                    model: page.emojis
                    Label {
                        textFormat: Text.StyledText
                        text: backend.threemaEmoji ? Fmt.markEmoji(modelData, Theme.iconSizeLarge) : modelData
                        font.pixelSize: Theme.fontSizeHuge
                    }
                }
            }

            Item {
                width: parent.width
                height: Theme.itemSizeLarge
                visible: page.step === "starting" || page.step === "verify"
                BusyIndicator {
                    anchors.centerIn: parent
                    size: BusyIndicatorSize.Large
                    running: parent.visible
                }
            }

            ErrorLabel {
                visible: page.step === "failed"
                text: page.errorText
            }

            Button {
                anchors.horizontalCenter: parent.horizontalCenter
                visible: page.step === "failed"
                //% "Try again"
                text: qsTrId("threesea-bt-link-setup-again")
                onClicked: page.start()
            }
        }

        VerticalScrollDecorator { }
    }
}

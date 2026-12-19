// SPDX-License-Identifier: GPL-3.0-only
import QtQuick 2.6
import Sailfish.Silica 1.0
import "pages"

ApplicationWindow {
    id: window

    // The start-up's page decides from the backend's state; the cover comes in Phase 3.
    initialPage: Component { StartupPage { } }
    cover: Qt.resolvedUrl("cover/CoverPage.qml")
    allowedOrientations: defaultAllowedOrientations

    // A core event the UI wants (authState, playbackState, …): kept for the pages that follow.
    property string lastEvent: ""
    property var lastEventData: ({})

    Connections {
        target: backend
        onCoreEvent: {
            window.lastEvent = name
            window.lastEventData = data
        }
    }

    function showStartupPage() {
        pageStack.replace(Qt.resolvedUrl("pages/StartupPage.qml"))
    }
}

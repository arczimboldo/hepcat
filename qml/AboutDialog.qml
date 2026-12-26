// Which Hepcat this is: its version and how it was packaged.

import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

Kirigami.Dialog {
    id: dialog

    required property var mixer

    title: "About Hepcat"
    preferredWidth: Kirigami.Units.gridUnit * 20
    padding: Kirigami.Units.largeSpacing
    standardButtons: Kirigami.Dialog.Close

    ColumnLayout {
        spacing: Kirigami.Units.smallSpacing

        Kirigami.Icon {
            source: "qrc:/qt/qml/org/hepcat/icons/hepcat.svg"
            Layout.preferredWidth: Kirigami.Units.iconSizes.huge
            Layout.preferredHeight: Kirigami.Units.iconSizes.huge
            Layout.alignment: Qt.AlignHCenter
        }
        Kirigami.Heading {
            text: "Hepcat"
            Layout.alignment: Qt.AlignHCenter
        }
        Kirigami.SelectableLabel {
            text: "Version " + dialog.mixer.version() + "\n" + dialog.mixer.packageType()
            horizontalAlignment: Text.AlignHCenter
            Layout.fillWidth: true
        }
        QQC2.Label {
            text: "Audio mixer for PipeWire, under the MIT license"
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.WordWrap
            opacity: 0.7
            Layout.fillWidth: true
            Layout.topMargin: Kirigami.Units.largeSpacing
        }
        Kirigami.UrlButton {
            text: "Website and source code"
            url: "https://github.com/arczimboldo/hepcat"
            Layout.alignment: Qt.AlignHCenter
        }
    }
}

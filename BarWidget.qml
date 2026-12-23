import QtQuick
import qs.Commons
import qs.Ui

BarWidget {
  id: root
  moduleName: "io.github.ianmove.synthdir84"
  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight

  readonly property string launcher: decodeURIComponent(Qt.resolvedUrl("omarchy.sh").toString().replace(/^file:\/\//, ""))
  Translations { id: strings; directory: Qt.resolvedUrl("i18n") }

  BarIconButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    iconComponent: Image {
      source: Qt.resolvedUrl("assets/synthdir84.svg")
      sourceSize: Qt.size(64, 64)
      mipmap: true
    }
    tooltipText: strings.t("tooltip").replace(/[<>]/g, "")
    pressFeedbackButtons: Qt.LeftButton | Qt.RightButton
    onPressed: function(mouseButton) {
      if (mouseButton !== Qt.LeftButton && mouseButton !== Qt.RightButton) return
      const args = ["bash", root.launcher, strings.baseLanguage === "es" ? "es" : "en"]
      if (mouseButton === Qt.RightButton) args.push("--anonymous")
      Util.execArgv(args)
    }
  }
}

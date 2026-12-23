import QtQuick
import Quickshell

// Omarchy carga el servicio una vez al activar el plugin, aunque haya varias barras.
QtObject {
  Component.onCompleted: {
    const script = decodeURIComponent(Qt.resolvedUrl("desktop.sh").toString().replace(/^file:\/\//, ""))
    Quickshell.execDetached(["bash", script])
  }
}

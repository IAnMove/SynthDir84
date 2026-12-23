#!/usr/bin/env bash
# Prueba el QML en una barra aislada. El lanzador de prueba solo apunta los argumentos.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
omarchy plugin validate .
bash -n omarchy.sh
jq -e -s '(.[0] | keys) == (.[1] | keys)' i18n/{en,es}.json >/dev/null

tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
mkdir "$tmp"/{shell,plugin,bin}
for item in "$OMARCHY_PATH"/shell/*; do
  [[ ${item##*/} == shell.qml ]] || ln -s "$item" "$tmp/shell/"
done
cp -r BarWidget.qml i18n "$tmp/plugin/"
echo 'printf "%s\n" "$*" >> "$(dirname "$0")/clicks"' > "$tmp/plugin/omarchy.sh"
# Ni la notificación ni el texto del botón deben interpretar etiquetas HTML.
jq '.tooltip = "<img>Prueba" | .display = "<img>Prueba"' i18n/es.json > "$tmp/plugin/i18n/es.json"
cp omarchy.sh "$tmp/plugin/real.sh"
printf '#!/bin/sh\necho "$@"\n' > "$tmp/bin/notify-send"
chmod +x "$tmp/bin/notify-send"
if DISPLAY= PATH="$tmp/bin:$PATH" bash "$tmp/plugin/real.sh" es > "$tmp/notice" 2>&1; then
  exit 1
fi
grep -q 'imgPrueba' "$tmp/notice"
if grep -q '<img>' "$tmp/notice"; then exit 1; fi

cat > "$tmp/shell/shell.qml" <<'QML'
import QtQuick
import Quickshell

ShellRoot {
  Item {
    id: host
    Component.onCompleted: {
      const component = Qt.createComponent(Quickshell.env("WIDGET_URL"))
      if (component.status !== Component.Ready) throw new Error(component.errorString())
      const widget = component.createObject(host)
      const button = widget.children[0]
      console.log("TOOLTIP " + button.tooltipText)
      button.triggerPress(Qt.LeftButton)
      button.triggerPress(Qt.RightButton)
      button.triggerPress(Qt.MiddleButton)
      Qt.callLater(Qt.quit)
    }
  }
}
QML
for lang in es en de; do
  echo "$lang" > "$tmp/language"
  : > "$tmp/plugin/clicks"
  WIDGET_URL="file://$tmp/plugin/BarWidget.qml" OMARCHY_LANGUAGE_FILE="$tmp/language" \
    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
    timeout 10 quickshell -p "$tmp/shell" --no-color > "$tmp/log" 2>&1 || { cat "$tmp/log"; exit 1; }
  for i in {1..50}; do
    [[ $(wc -l < "$tmp/plugin/clicks") -ge 2 ]] && break
    sleep 0.1
  done
  if [[ $lang == es ]]; then
    grep -q "TOOLTIP imgPrueba" "$tmp/log"
    app_lang=es
  else
    grep -q "TOOLTIP SynthDir84" "$tmp/log"
    app_lang=en
  fi
  diff -u <(printf '%s\n' "$app_lang" "$app_lang --anonymous") <(LC_ALL=C sort "$tmp/plugin/clicks")
done
echo "Omarchy OK"

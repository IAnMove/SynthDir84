#!/usr/bin/env bash
# Prueba el QML en una barra aislada. El lanzador de prueba solo apunta los argumentos.
set -euo pipefail
cd -- "$(dirname -- "$0")/.."
omarchy plugin validate .
bash -n omarchy.sh
bash -n desktop.sh
jq -e -s '(.[0] | keys) == (.[1] | keys)' i18n/{en,es}.json >/dev/null

tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export HOME="$tmp/home" XDG_DATA_HOME="$tmp/data" XDG_CONFIG_HOME="$tmp/config"
export XDG_CACHE_HOME="$tmp/cache" XDG_STATE_HOME="$tmp/state" XDG_RUNTIME_DIR="$tmp/run"
mkdir -m 700 "$tmp"/{shell,plugin,bin,home,data,config,cache,state,run}
entry="$XDG_DATA_HOME/applications/synthdir84.desktop"
for item in "$OMARCHY_PATH"/shell/*; do
  [[ ${item##*/} == shell.qml ]] || ln -s "$item" "$tmp/shell/"
done
cp -r BarWidget.qml Service.qml desktop.sh manifest.json i18n "$tmp/plugin/"
install -Dm644 assets/synthdir84.svg "$tmp/plugin/assets/synthdir84.svg"
cat > "$tmp/plugin/omarchy.sh" <<'SH'
#!/bin/sh
printf "%s\n" "$*" >> "$(dirname "$0")/clicks"
SH
chmod +x "$tmp/plugin/omarchy.sh"
# Ni la notificación ni el texto del botón deben interpretar etiquetas HTML.
jq '.tooltip = "<img>Prueba" | .display = "<img>Prueba"' i18n/es.json > "$tmp/plugin/i18n/es.json"
cp omarchy.sh "$tmp/plugin/real.sh"
printf '#!/bin/sh\necho "$@"\n' > "$tmp/bin/notify-send"
chmod +x "$tmp/bin/notify-send"
export PATH="$tmp/bin:$PATH"
if DISPLAY= bash "$tmp/plugin/real.sh" es > "$tmp/notice" 2>&1; then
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
    function load(name) {
      const component = Qt.createComponent(Quickshell.env("PLUGIN_URL") + name)
      if (component.status !== Component.Ready) throw new Error(component.errorString())
      return component.createObject(host)
    }
    Component.onCompleted: {
      load("Service.qml")
      const widget = load("BarWidget.qml")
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
  PLUGIN_URL="file://$tmp/plugin/" OMARCHY_LANGUAGE_FILE="$tmp/language" \
    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software \
    timeout 10 quickshell -p "$tmp/shell" --no-color > "$tmp/log" 2>&1 || { cat "$tmp/log"; exit 1; }
  for i in {1..50}; do
    [[ -s $entry && $(wc -l < "$tmp/plugin/clicks") -ge 2 ]] && break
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

  grep -Fxq "Exec=\"$tmp/plugin/omarchy.sh\"" "$entry"
  grep -Fxq "Exec=\"$tmp/plugin/omarchy.sh\" --anonymous" "$entry"
  grep -Fxq "TryExec=$tmp/plugin/omarchy.sh" "$entry"
  grep -Fxq 'StartupWMClass=synthdir84' "$entry"
  grep -Fxq "Icon=$tmp/plugin/assets/synthdir84.svg" "$entry"
  if command -v desktop-file-validate >/dev/null; then desktop-file-validate "$entry"; fi
  before=$(stat -c '%i %y' "$entry")
  bash "$tmp/plugin/desktop.sh"
  [[ $(stat -c '%i %y' "$entry") == "$before" ]]
  bash "$tmp/plugin/desktop.sh" --remove
  [[ ! -e $entry ]]
done

# Una entrada del usuario con el mismo nombre se conserva al instalar y al quitar.
printf '[Desktop Entry]\nName=Otro\nType=Application\nExec=true\n' > "$tmp/other"
cp "$tmp/other" "$entry"
bash "$tmp/plugin/desktop.sh" 2>"$tmp/conflict"
cmp "$tmp/other" "$entry"
bash "$tmp/plugin/desktop.sh" --remove 2>"$tmp/conflict"
cmp "$tmp/other" "$entry"
echo "Omarchy OK"

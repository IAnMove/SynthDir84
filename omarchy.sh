#!/usr/bin/env bash
# Lanzador del widget. Cargo decide si hay que recompilar tras una actualización.
set -euo pipefail

dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
cache=${XDG_CACHE_HOME:-"$HOME/.cache"}/synthdir84
bin=$cache/target/release/synthdir84
case ${1:-} in
  es|en) lang=$1; shift ;;
  *)
    # El menú de aplicaciones abre el lanzador sin pasar por el widget.
    case "$(omarchy language 2>/dev/null || true)" in
      es|es-*) lang=es ;;
      *) lang=en ;;
    esac ;;
esac

avisar() {
  local mensaje
  mensaje=$(jq -r --arg clave "$1" '.[$clave] | gsub("[<>]"; "")' "$dir/i18n/$lang.json")
  printf 'SynthDir84: %s\n' "$mensaje" >&2
  notify-send --app-name=SynthDir84 --icon="$dir/assets/synthdir84.svg" SynthDir84 "$mensaje" || true
}

if [[ -z ${DISPLAY:-} && ${1:-} != --help ]]; then
  avisar display
  exit 1
fi
if ! command -v cargo >/dev/null; then
  avisar missing
  exit 1
fi

# La barra vigila el árbol del plugin. Guardar aquí el resultado evita una
# recarga por cada archivo de Cargo y deja limpio el clon de Git.
if ! mkdir -p -- "$cache" || ! exec 9>"$cache/build.lock"; then
  avisar cache
  exit 1
fi
# Varios clics durante la primera compilación solo deben abrir una ventana.
flock -n 9 || exit 0
if [[ ! -x $bin || $dir/Cargo.lock -nt $bin || $dir/src/main.rs -nt $bin ]]; then
  avisar building
fi
if ! (cd -- "$dir" && cargo build --release --locked -j "${CARGO_BUILD_JOBS:-4}" --target-dir "$cache/target") >"$cache/build.log" 2>&1; then
  avisar failed
  exit 1
fi
exec 9>&-
exec "$bin" --lang "$lang" "$@"

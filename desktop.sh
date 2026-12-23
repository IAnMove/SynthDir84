#!/usr/bin/env bash
# Registro local en el buscador y la cuadrícula de aplicaciones de Omarchy.
set -euo pipefail

dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
apps=${XDG_DATA_HOME:-"$HOME/.local/share"}/applications
entry=$apps/synthdir84.desktop
owner=X-SynthDir84-Plugin=io.github.ianmove.synthdir84

# Respetar accesos del usuario, incluidos enlaces rotos.
if [[ -L $entry || -e $entry ]]; then
  if [[ -L $entry || ! -f $entry ]] || ! grep -Fxq -- "$owner" "$entry"; then
    echo "SynthDir84: existing launcher belongs to another installation" >&2
    exit 0
  fi
fi
if [[ ${1:-} == --remove ]]; then
  [[ ! -f $entry ]] || unlink "$entry"
  exit 0
fi

# Exec se interpreta dos veces (valor .desktop y argumentos). El programa
# se ejecuta directamente, sin pasar las rutas por un intérprete de órdenes.
[[ $dir != *[[:cntrl:]]* && $apps == /* ]] || exit 1
path=${dir//\\/\\\\}
command=$(printf '%s' "$dir/omarchy.sh" | sed 's/["`$\\]/\\\\&/g; s/%/%%/g')
content=$(cat <<DESKTOP
[Desktop Entry]
Type=Application
Name=SynthDir84
GenericName=3D File Explorer
GenericName[es]=Explorador de archivos 3D
Comment=Explore your folders in a neon city
Comment[es]=Recorre tus carpetas en una ciudad de neón
Keywords=explorador;archivos;carpetas;3D;synth;file manager;files;folders;neon;retro;
Exec="$command"
TryExec=$path/omarchy.sh
Icon=$path/assets/synthdir84.svg
StartupWMClass=synthdir84
Terminal=false
Categories=System;FileTools;FileManager;
Actions=Anonymous;
$owner

[Desktop Action Anonymous]
Name=Anonymous mode
Name[es]=Modo anónimo
Exec="$command" --anonymous
DESKTOP
)

# No generar eventos en el directorio que vigila el menú en cada recarga.
if cmp -s -- "$entry" - <<<"$content"; then exit 0; fi
mkdir -p -- "$apps"
tmp=$(mktemp "$apps/.synthdir84.XXXXXXXX")
trap 'unlink "$tmp"' EXIT
printf '%s\n' "$content" > "$tmp"
chmod 644 "$tmp"
mv -T -- "$tmp" "$entry"
trap - EXIT

#!/bin/sh
# Exporta el ícono de aiSuited desde su escena 3D (fuente/icono.html): la escena Three.js de la
# portada de aisuited.net (letras de metal, luces y entorno) con un trébol de metal azul (el azul
# de la app, ui/style.css; la web sigue con el trébol verde).
#
#   icon.png             512 px, la composición elegida (por defecto C-aiS: trébol grande detrás y «aiS»)
#   icon.ico             48–256 px de esa composición; 24 y 32 px su versión reforzada (C-aiS-chico)
#                        y 16 px el trébol solo, que es lo único que se lee a ese tamaño
#   ../icons-lite/       los mismos icon.png e icon.ico: aiSuited Lite lleva el mismo ícono
#   ui/marca/trebol.png  solo el trébol, para el riel y la cabecera compacta (176 px, se ve a 44)
#
# Hace falta Node 22 o posterior, Chromium (o CHROMIUM=/ruta) e ImageMagick 7 (magick).
# Three.js 0.160.0 (MIT) se baja con npm la primera vez; con THREE_DIR=/ruta/a/three se usa una copia.
# Uso: sh escritorio/icons/exportar.sh
#   VARIANTE=A|B|C|C-aiS elige la composición; CHICA (24–32 px) y MINI (16 px): chico o C-aiS-chico.
set -eu
cd "$(dirname "$0")"
variante=${VARIANTE:-C-aiS}
chica=${CHICA:-C-aiS-chico}
mini=${MINI:-chico}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

if [ -z "${THREE_DIR:-}" ]; then
  (cd "$tmp" && npm pack three@0.160.0 --silent >/dev/null && tar xzf three-0.160.0.tgz)
  THREE_DIR="$tmp/package"
fi
THREE_DIR="$THREE_DIR" node fuente/exportar.cjs "$tmp/render" 1024 >/dev/null

# Reduce en luz lineal con Lanczos; de 32 px hacia abajo, un enfoque leve.
reducir() {
  extra=""
  [ "$2" -le 32 ] && extra="-unsharp 0x0.5+0.6+0.01"
  # shellcheck disable=SC2086
  magick "$1" -colorspace RGB -filter Lanczos -resize "$2x$2" -colorspace sRGB $extra -strip -define png:color-type=6 "$3"
}
reducir "$tmp/render/$variante.png" 512 icon.png
for s in 256 128 64 48; do reducir "$tmp/render/$variante.png" "$s" "$tmp/$s.png"; done
for s in 32 24; do reducir "$tmp/render/$chica.png" "$s" "$tmp/$s.png"; done
reducir "$tmp/render/$mini.png" 16 "$tmp/16.png"
magick "$tmp/256.png" "$tmp/128.png" "$tmp/64.png" "$tmp/48.png" "$tmp/32.png" "$tmp/24.png" "$tmp/16.png" icon.ico
cp icon.png icon.ico ../icons-lite/
mkdir -p ../../ui/marca
reducir "$tmp/render/chico.png" 176 ../../ui/marca/trebol.png

#!/bin/sh
# aiSuited Lite lleva el mismo ícono que aiSuited (la C-aiS: trébol grande detrás y «aiS»).
# Lo exporta ../icons/exportar.sh, que deja icon.png e icon.ico también en esta carpeta.
# Uso: sh escritorio/icons-lite/exportar.sh
set -eu
exec sh "$(dirname "$0")/../icons/exportar.sh"

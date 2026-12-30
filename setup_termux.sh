#!/data/data/com.termux/files/usr/bin/bash
# Instalador ligero de Sello (.sllo) para Termux y Linux.
# Por defecto descarga el binario precompilado (~1-2 MB) desde GitHub Releases
# para que NO necesites instalar el pesado compilador de Rust en tu teléfono.
#
# Uso normal (sin Rust):
#   ./setup_termux.sh
#
# Uso opcional si deseas compilar localmente desde código fuente:
#   ./setup_termux.sh --from-source

set -euo pipefail

REPO_RELEASES_BASE="https://github.com/LuisAlejandro544/Sello/releases/latest/download"
FROM_SOURCE=false

if [ "${1:-}" = "--from-source" ]; then
  FROM_SOURCE=true
fi

echo "=========================================="
echo "   Instalador de Sello (.sllo) - Termux"
echo "=========================================="

# Detectar arquitectura y sistema operativo.
ARCH="$(uname -m)"
echo "Arquitectura detectada: ${ARCH}"

IS_TERMUX=false
if command -v pkg >/dev/null 2>&1 || [ -d "/data/data/com.termux/files/usr/bin" ]; then
  IS_TERMUX=true
fi

if [ "${IS_TERMUX}" = "true" ]; then
  case "${ARCH}" in
    aarch64|arm64)
      ASSET_NAME="sello-android-arm64"
      echo "Perfil: Android/Termux 64 bits (${ASSET_NAME})"
      ;;
    armv7l|armv8l|arm)
      ASSET_NAME="sello-android-armv7"
      echo "Perfil: Android/Termux 32 bits (${ASSET_NAME})"
      ;;
    *)
      echo "Arquitectura Android no esperada (${ARCH}). Prueba con --from-source."
      exit 1
      ;;
  esac
else
  case "${ARCH}" in
    x86_64|amd64)
      ASSET_NAME="sello-linux-x86_64"
      echo "Perfil: Linux 64 bits (${ASSET_NAME})"
      ;;
    *)
      echo "No hay binario precompilado para ${ARCH}. Prueba con --from-source."
      exit 1
      ;;
  esac
fi

# Instalar únicamente utilidades ligeras (curl + ffmpeg opcional para videos .mp4 y bench).
if [ "${IS_TERMUX}" = "true" ]; then
  echo ""
  echo "[1/4] Instalando utilidades ligeras (curl y ffmpeg, SIN instalar Rust)..."
  pkg update -y
  if [ "${FROM_SOURCE}" = "true" ]; then
    pkg install -y curl ffmpeg rust
  else
    pkg install -y curl ffmpeg
  fi

  if [ ! -d "${HOME}/storage/shared" ]; then
    echo ""
    echo "[2/4] Solicitando permiso de almacenamiento para acceder a tu galería..."
    echo "      Acepta el aviso de Android cuando aparezca."
    termux-setup-storage || true
    sleep 2
  else
    echo "[2/4] Permiso de almacenamiento ya configurado."
  fi

  STICKERS_DIR="${HOME}/storage/shared/Stickers"
  BIN_DEST="${PREFIX}/bin/sello"
else
  echo ""
  echo "[1/4] Entorno Linux detectado (asegúrate de tener curl y ffmpeg)."
  STICKERS_DIR="${PWD}/Stickers"
  mkdir -p "${HOME}/.local/bin"
  BIN_DEST="${HOME}/.local/bin/sello"
fi

mkdir -p "${STICKERS_DIR}"
echo "Carpeta de salida de stickers: ${STICKERS_DIR}"

if [ "${FROM_SOURCE}" = "true" ]; then
  SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
  SELLO_DIR="${SCRIPT_DIR}/sello"
  echo ""
  echo "[3/4] Compilando Sello desde código fuente..."
  cargo check --manifest-path "${SELLO_DIR}/Cargo.toml" --all-targets
  cargo build --release --manifest-path "${SELLO_DIR}/Cargo.toml"
  cp "${SELLO_DIR}/target/release/sello" "${BIN_DEST}"
  chmod +x "${BIN_DEST}"
  cargo clean --manifest-path "${SELLO_DIR}/Cargo.toml"
else
  echo ""
  echo "[3/4] Descargando binario listo desde GitHub Releases..."
  URL="${REPO_RELEASES_BASE}/${ASSET_NAME}"
  TMP_BIN="$(mktemp)"
  if ! curl -fSL "${URL}" -o "${TMP_BIN}"; then
    rm -f "${TMP_BIN}"
    echo ""
    echo "Error: no se pudo descargar ${URL}"
    echo "Verifica que ya hayas ejecutado el flujo manual en GitHub Actions para crear un Release:"
    echo "  https://github.com/LuisAlejandro544/Sello/releases"
    exit 1
  fi

  # Verificar integridad SHA256 si está disponible.
  TMP_SUMS="$(mktemp)"
  if curl -fsSL "${REPO_RELEASES_BASE}/SHA256SUMS.txt" -o "${TMP_SUMS}" && command -v sha256sum >/dev/null 2>&1; then
    EXPECTED="$(grep " ${ASSET_NAME}$" "${TMP_SUMS}" | awk '{print $1}' || true)"
    if [ -n "${EXPECTED}" ]; then
      ACTUAL="$(sha256sum "${TMP_BIN}" | awk '{print $1}')"
      if [ "${EXPECTED}" != "${ACTUAL}" ]; then
        rm -f "${TMP_BIN}" "${TMP_SUMS}"
        echo "Error: la suma SHA256 del binario descargado no coincide."
        exit 1
      fi
      echo "Integridad SHA256 verificada OK."
    fi
  fi
  rm -f "${TMP_SUMS}"

  mv "${TMP_BIN}" "${BIN_DEST}"
  chmod +x "${BIN_DEST}"
fi

echo ""
echo "[4/4] Ejecutando diagnóstico del dispositivo..."
"${BIN_DEST}" doctor || true

echo ""
echo "=========================================="
echo " ¡Listo! Para abrir el menú interactivo:"
echo "   sello"
echo ""
echo " Carpeta de stickers: ${STICKERS_DIR}"
echo "=========================================="

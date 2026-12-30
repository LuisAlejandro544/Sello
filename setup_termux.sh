#!/data/data/com.termux/files/usr/bin/bash
# Script de instalación y configuración automática de Sello (.sllo) para Termux.
# Detecta arquitectura (32 o 64 bits), instala dependencias necesarias (Rust + FFmpeg),
# solicita permiso de almacenamiento para acceder a la galería y deja el comando
# `sello` listo para ejecutarse desde cualquier carpeta.

set -euo pipefail

echo "=========================================="
echo "   Instalador de Sello (.sllo) - Termux"
echo "=========================================="

# Detectar arquitectura real del dispositivo.
ARCH="$(uname -m)"
echo "Arquitectura detectada: ${ARCH}"
case "${ARCH}" in
  aarch64|arm64)
    echo "Modo: ARM 64 bits"
    ;;
  armv7l|armv8l|arm)
    echo "Modo: ARM 32 bits"
    ;;
  x86_64|amd64)
    echo "Modo: x86 64 bits"
    ;;
  i686|i386)
    echo "Modo: x86 32 bits"
    ;;
  *)
    echo "Aviso: arquitectura no común (${ARCH}), se intentará compilar igualmente."
    ;;
esac

# Comprobar si estamos en Termux para usar `pkg` y `termux-setup-storage`.
if command -v pkg >/dev/null 2>&1; then
  echo ""
  echo "[1/5] Actualizando paquetes e instalando Rust y FFmpeg..."
  pkg update -y
  pkg install -y rust ffmpeg

  if [ ! -d "${HOME}/storage/shared" ]; then
    echo ""
    echo "[2/5] Solicitando permiso de almacenamiento para leer tu galería..."
    echo "      Acepta el aviso de Android cuando aparezca."
    termux-setup-storage || true
    sleep 2
  else
    echo "[2/5] Permiso de almacenamiento ya configurado."
  fi

  STICKERS_DIR="${HOME}/storage/shared/Stickers"
else
  echo ""
  echo "[1/5] No se detectó Termux ('pkg'). Verifica que Rust y FFmpeg estén instalados."
  STICKERS_DIR="${PWD}/Stickers"
fi

mkdir -p "${STICKERS_DIR}"
echo "Carpeta de salida de stickers: ${STICKERS_DIR}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SELLO_DIR="${SCRIPT_DIR}/sello"

if [ ! -f "${SELLO_DIR}/Cargo.toml" ]; then
  echo "Error: no se encontró ${SELLO_DIR}/Cargo.toml"
  exit 1
fi

echo ""
echo "[3/5] Verificando código Rust (cargo check)..."
cargo check --manifest-path "${SELLO_DIR}/Cargo.toml" --all-targets

echo ""
echo "[4/5] Compilando binario optimizado (release)..."
cargo build --release --manifest-path "${SELLO_DIR}/Cargo.toml"

BIN_SRC="${SELLO_DIR}/target/release/sello"
if [ -n "${PREFIX:-}" ] && [ -d "${PREFIX}/bin" ]; then
  cp "${BIN_SRC}" "${PREFIX}/bin/sello"
  chmod +x "${PREFIX}/bin/sello"
  BIN_DEST="${PREFIX}/bin/sello"
else
  mkdir -p "${HOME}/.local/bin"
  cp "${BIN_SRC}" "${HOME}/.local/bin/sello"
  chmod +x "${HOME}/.local/bin/sello"
  BIN_DEST="${HOME}/.local/bin/sello"
fi

echo "Instalado en: ${BIN_DEST}"

echo ""
echo "[5/5] Limpiando carpeta target para ahorrar espacio en el teléfono..."
cargo clean --manifest-path "${SELLO_DIR}/Cargo.toml"

echo ""
echo "Ejecutando diagnóstico del dispositivo..."
"${BIN_DEST}" doctor || true

echo ""
echo "=========================================="
echo " ¡Listo! Para abrir el menú interactivo:"
echo "   sello"
echo ""
echo " Si no está en PATH, ejecútalo con:"
echo "   ${BIN_DEST}"
echo "=========================================="

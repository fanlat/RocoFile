#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR"

# 1. Prefer cargo-xwin (MSVC target, no mingw needed) if installed
if command -v cargo-xwin >/dev/null 2>&1; then
    echo "Compilando rocofile.exe con cargo-xwin (x86_64-pc-windows-msvc)..."
    cargo xwin build --release --target x86_64-pc-windows-msvc
    echo "Listo: $SCRIPT_DIR/target/x86_64-pc-windows-msvc/release/rocofile.exe"
    exit 0
fi

# 2. Otherwise use MinGW GNU target if x86_64-w64-mingw32-gcc and target stdlib are present
TARGET="x86_64-pc-windows-gnu"
SYSROOT="$(rustc --print sysroot)"

if [ -d "$SYSROOT/lib/rustlib/$TARGET" ] && command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
    echo "Compilando rocofile.exe con MinGW ($TARGET)..."
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc \
        cargo build --release --target "$TARGET"
    echo "Listo: $SCRIPT_DIR/target/$TARGET/release/rocofile.exe"
    exit 0
fi

echo "Faltan herramientas para compilar el .exe de Windows desde este Linux:"
if [ ! -d "$SYSROOT/lib/rustlib/$TARGET" ]; then
    echo "  - Target de Rust faltante: $TARGET (o x86_64-pc-windows-msvc)"
    echo "    Instala rustup y ejecuta: rustup target add $TARGET"
fi
if ! command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
    echo "  - Compilador/linker MinGW faltante: x86_64-w64-mingw32-gcc"
    echo "    En Arch/CachyOS: sudo pacman -S mingw-w64-gcc"
    echo "    En Debian/Ubuntu: sudo apt install mingw-w64"
    echo "    En Fedora: sudo dnf install mingw64-gcc"
fi
echo ""
echo "Alternativa sin instalar MinGW: sube el repo a GitHub y ejecuta el workflow"
echo "'.github/workflows/build-windows.yml' para descargar rocofile.exe ya compilado."
exit 1

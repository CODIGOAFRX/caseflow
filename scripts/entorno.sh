# Sólo hace falta en el portátil de desarrollo (Windows con toolchain GNU): source scripts/entorno.sh
# El enlazador de MinGW falla con rutas que llevan espacios, y la carpeta de usuario los lleva,
# así que se usa una copia de MinGW y una carpeta de compilación bajo C:\Users\Public.
# En cualquier otro equipo basta con `cargo run`.
export PATH="$HOME/.cargo/bin:/c/Users/Public/mingw64/bin:$PATH"
export CARGO_TARGET_DIR="C:/Users/Public/caseflow-target"

# Wspolne ustawienia budowania dla Windowsa (source): Rust, kompilator C++ i OpenCASCADE 7.6.3 (#25, 2026-12-16).
# OpenCASCADE i kompilator: ~/WEDM/APLIKACJE/occt-windows (sklada je zbuduj_occt.sh).
OCCT_WIN=${OCCT_WIN:-$HOME/WEDM/APLIKACJE/occt-windows}
cel=x86_64-pc-windows-gnu; G=$OCCT_WIN/gcc/usr/bin
C=$HOME/WEDM/APLIKACJE/rust # Rust z systemu (rustup) albo z dysku komputera, na ktorym program powstal
if [ -d "$C/cargo" ]; then export RUSTUP_HOME=$C/rustup CARGO_HOME=$C/cargo PATH=$C/cargo/bin:$PATH CARGO_NET_OFFLINE=true; fi
export OCCT_INCLUDE=$OCCT_WIN/gotowe/inc OCCT_LIB=$OCCT_WIN/gotowe/win64/gcc/lib
export CXX_x86_64_pc_windows_gnu=$G/x86_64-w64-mingw32-g++-posix CC_x86_64_pc_windows_gnu=$G/x86_64-w64-mingw32-gcc-posix
export AR_x86_64_pc_windows_gnu=$G/x86_64-w64-mingw32-ar CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=$G/x86_64-w64-mingw32-gcc-posix

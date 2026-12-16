#!/bin/bash
# OpenCASCADE 7.6.3 dla Windowsa (mingw-w64, kompilacja na Linuksie) - silnik bryl WEDMCAD (zgl. 25, 2026-12-16).
# Ta sama wersja co w Linuksie, zeby modele wychodzily tak samo. Tylko potrzebne biblioteki, bez okien i bez TBB.
# libstdc++ i libgcc jako osobne DLL (nie wlinkowane): wyjatek rzucony w jednej bibliotece OCCT musi dac sie zlapac w programie.
# Kompilator g++ rozpakowany z paczek Ubuntu do ./gcc (bez instalowania w systemie). Wynik: ./gotowe/{bin,include}
set -euo pipefail
T=${OCCT_WIN:-$HOME/WEDM/APLIKACJE/occt-windows}; mkdir -p "$T/deb"; cd "$T"
[ -d zrodla ] || git clone --depth 1 --branch V7_6_3 https://github.com/Open-Cascade-SAS/OCCT.git zrodla
if [ ! -x gcc/usr/bin/x86_64-w64-mingw32-g++-posix ]; then
    (cd deb && apt-get download g++-mingw-w64-x86-64-posix gcc-mingw-w64-x86-64-posix gcc-mingw-w64-x86-64-posix-runtime gcc-mingw-w64-base mingw-w64-x86-64-dev mingw-w64-common binutils-mingw-w64-x86-64)
    mkdir -p gcc; for d in deb/*.deb; do dpkg -x "$d" gcc; done
fi
B=$T/gcc/usr/bin
printf '#include <iostream>\n#include <thread>\nint main(){std::thread t([]{std::cout<<1;});t.join();}\n' > proba.cpp
$B/x86_64-w64-mingw32-g++-posix -static proba.cpp -o proba.exe && echo "kompilator dziala"
cat > mingw.cmake <<X
set(CMAKE_SYSTEM_NAME Windows)
set(CMAKE_SYSTEM_PROCESSOR x86_64)
set(CMAKE_C_COMPILER $B/x86_64-w64-mingw32-gcc-posix)
set(CMAKE_CXX_COMPILER $B/x86_64-w64-mingw32-g++-posix)
set(CMAKE_RC_COMPILER $B/x86_64-w64-mingw32-windres)
set(CMAKE_FIND_ROOT_PATH_MODE_PROGRAM NEVER)
set(CMAKE_FIND_ROOT_PATH_MODE_LIBRARY ONLY)
set(CMAKE_FIND_ROOT_PATH_MODE_INCLUDE ONLY)
X
# prefix-map: komunikaty bledow OCCT zawieraja sciezke pliku - bez sciezek komputera, na ktorym budowano
cmake -S zrodla -B budowa -G Ninja -DCMAKE_TOOLCHAIN_FILE="$T/mingw.cmake" -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_INSTALL_PREFIX="$T/gotowe" -DINSTALL_DIR="$T/gotowe" -DBUILD_LIBRARY_TYPE=Shared \
  -DBUILD_MODULE_ApplicationFramework=OFF -DBUILD_MODULE_DataExchange=OFF -DBUILD_MODULE_Draw=OFF \
  -DBUILD_MODULE_FoundationClasses=OFF -DBUILD_MODULE_ModelingAlgorithms=OFF -DBUILD_MODULE_ModelingData=OFF \
  -DBUILD_MODULE_Visualization=OFF -DBUILD_DOC_Overview=OFF -DBUILD_Inspector=OFF \
  "-DBUILD_ADDITIONAL_TOOLKITS=TKFillet;TKOffset;TKMesh;TKFeat;TKSTL;TKSTEP;TKBool" \
  -DUSE_TBB=OFF -DUSE_FREETYPE=OFF -DUSE_FREEIMAGE=OFF -DUSE_TK=OFF -DUSE_VTK=OFF -DUSE_RAPIDJSON=OFF "-DCMAKE_CXX_FLAGS=-ffile-prefix-map=$T/zrodla=occt -ffile-prefix-map=$T=occt" "-DCMAKE_SHARED_LINKER_FLAGS="
nice ninja -C budowa install
find gotowe -name '*.dll' | xargs ls -la

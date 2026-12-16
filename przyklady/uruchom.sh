#!/bin/bash
# Przebudowuje wszystkie przyklady, zapisuje STEP do przyklady/wyniki/ i (opcjonalnie) sprawdza je FreeCAD-em.
#   ./przyklady/uruchom.sh            -> STEP + tabela
#   ./przyklady/uruchom.sh freecad    -> dodatkowo kontrola FreeCAD (freecad -c)
cd "$(dirname "$0")/.."
WEDMCAD=./target/release/wedmcad
[ -x $WEDMCAD ] || { echo "Najpierw: ./buduj.sh"; exit 1; }
mkdir -p przyklady/wyniki
for f in przyklady/0*.bryla; do
  n=$(basename "$f" .bryla)
  $WEDMCAD eksport "$f" "przyklady/wyniki/$n.step" --json > "przyklady/wyniki/$n.json" || echo "BŁĄD: $f"
done
if [ "$1" = freecad ]; then
  QT_QPA_PLATFORM=offscreen timeout 60 env STEPDIR=$(pwd)/przyklady/wyniki freecad -c "$(pwd)/przyklady/fc_check.py" < /dev/null > /dev/null 2>&1
  cat przyklady/wyniki/freecad_check.json
fi

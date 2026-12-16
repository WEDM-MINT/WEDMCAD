# Niezalezna kontrola plikow STEP programem FreeCAD (tryb konsolowy):
#   STEPDIR=przyklady/wyniki freecad -c przyklady/fc_check.py
# Dla kazdego *.step: liczba bryl, objetosc, isValid, liczba scian -> freecad_check.json
import glob, json, os
import Part
res = []
for f in sorted(glob.glob(os.environ['STEPDIR'] + '/*.step')):
    try:
        s = Part.read(f)
        res.append({"plik": os.path.basename(f), "bryl": len(s.Solids), "objetosc": round(s.Volume, 4), "isValid": bool(s.isValid()), "scian": len(s.Faces)})
    except Exception as e:
        res.append({"plik": os.path.basename(f), "blad": str(e)})
json.dump(res, open(os.environ['STEPDIR'] + '/freecad_check.json', 'w'), indent=1)
os._exit(0)

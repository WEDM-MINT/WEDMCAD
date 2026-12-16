# Format pliku `.bryla` (wersja 0.1)

Model to zwykły plik tekstowy UTF-8. Program `bryly` czyta go od góry do dołu i wykonuje **cechy po kolei**
(historia cech). Po każdej cesze sprawdza poprawność bryły; błąd zatrzymuje przebudowę na tej cesze, a wyniki sprzed błędu zostają.

## Zasady ogólne
- Jedno polecenie = jedna linia. Linia **wcięta** (spacją/tabem) albo kończąca się `\` jest dalszym ciągiem poprzedniej.
- `#` zaczyna komentarz do końca linii.
- Słowa kluczowe: wielkość liter i polskie znaki nie mają znaczenia (`wyciągnij` = `wyciagnij` = `WYCIAGNIJ`).
  Nazwy własne (parametry, szkice, bryły) rozróżniają wielkość liter (`L` != `l`).
- Nazwy: litery, cyfry, `_`; nie mogą nazywać się `mm cm m deg st rad pi` (to jednostki i stała).
- Każda nazwa (szkic, ścieżka, bryła, cecha) jest **unikalna** w modelu.

## Parametry i wyrażenia
```
L = 24 m          # liczba z jednostką: mm (domyślnie), cm, m
h = L/20          # wyrażenia: + - * / ^ ( ) oraz funkcje
kat = 30 deg      # kąty: deg / st (stopnie), rad; liczba bez jednostki w kącie = stopnie
n = 5             # liczby bez jednostki (np. liczba kopii)
```
- Wewnątrz wszystko jest w **mm** (kąty w stopniach). `24 m` = 24000.
- Jednostka stoi po liczbie: `0.3 m`, `1.5 cm`, `(L/2) m`.
- Funkcje: `sqrt sin cos tan asin acos atan atan2 abs min max round floor ceil pow ln log`, stała `pi`. Trygonometria w stopniach.
- Parametr może używać wcześniejszych parametrów. Można go zmienić z konsoli: `bryly ustaw model.bryla L=30m`.
- Uwaga na minus w liście argumentów: `L -5` to dwa argumenty (`L` i `-5`); dla odejmowania pisz `L - 5` albo `L-5`.

## Szkic
```
szkic NAZWA na PŁASZCZYZNA [z=PRZESUNIĘCIE]: element element ...
```
Płaszczyzny (układ współrzędnych szkicu: pierwsza, druga współrzędna -> normalna):
| płaszczyzna | 1. współrz. | 2. współrz. | normalna (kierunek wyciągnięcia) | przesunięcie |
|---|---|---|---|---|
| `XY` | X | Y | +Z | `z=` |
| `XZ` | X | Z | **-Y** (jak we FreeCAD) | `y=` |
| `YZ` | Y | Z | +X | `x=` |

Na ścianie bryły: `na BRYŁA.gora` (też `dol lewa prawa przod tyl`: ściana płaska o danej normalnej, najbardziej na zewnątrz;
`przod` = -Y, `tyl` = +Y, `lewa` = -X, `prawa` = +X) albo `na BRYŁA.sciana(reguły)`. Współrzędne w szkicu na ścianie
osiowej są **globalne** (np. na `plyta.gora` punkt `10,20` to X=10, Y=20). Domyślny kierunek wyciągnięcia ze ściany = na zewnątrz bryły.

Elementy szkicu:
- `prostokat x1,y1 x2,y2` - przeciwległe narożniki
- `okrag cx,cy r=R` (albo `d=ŚREDNICA`)
- `polilinia p1 p2 p3 ... [zamknieta]` - punkty `x,y`; po drodze: `luk xm,ym xk,yk` (łuk od ostatniego punktu przez punkt pośredni do końcowego)
  oraz `wyb B xk,yk` (łuk z wybrzuszeniem B = tan(kąt/4); dodatnie = wybrzuszenie w prawo od kierunku jazdy)
- do elementu można dodać szyk w płaszczyźnie: `okrag 25,25 r=10 szyk 20,20 co 45,45` (20x20 kopii co 45 mm w osi 1 i 2)

Kontury zamknięte leżące wewnątrz innych stają się otworami. Szkic z konturami otwartymi może służyć tylko jako ścieżka.

## Ścieżka 3D
```
sciezka NAZWA: x,y,z x,y,z luk xm,ym,zm xk,yk,zk x,y,z ...  [zamknieta]
```

## Cechy tworzące bryłę
Zapis `NAZWA = polecenie ...` (opcjonalnie `bryla NAZWA = ...`). Nazwa jest nazwą bryły i cechy.
```
b = wyciagnij SZKIC o DŁUGOŚĆ [symetrycznie] [przeciwnie] [pochylenie=KĄT]
wyciagnij SZKIC o DŁUGOŚĆ do BRYŁA                     # dodaje do istniejącej bryły (suma), nazwa niepotrzebna
b = obroc SZKIC wokol OŚ [kat=KĄT]                      # domyślnie 360
b = przeciagnij SZKIC po ŚCIEŻKA                         # profil prostopadły do początku ścieżki
b = przejscie SZKIC1 SZKIC2 [SZKIC3 ...] [gladkie]       # loft; bez 'gladkie' = powierzchnie rozwijalne (ruled)
b = suma A B C [zachowaj]      b = roznica A B C [zachowaj]      b = wspolna A B [zachowaj]
b = szyk A liniowy 4 co X=10 3 co Y=10                   # do 3 kierunków; wektor: X=.. Y=.. Z=.. albo dx,dy,dz
b = szyk A kolowy 8 wokol Z [kat=KĄT]                    # kat=360 (domyślnie): równo co 360/N
b = lustro A wzgledem YZ [x=0]                           # kopia lustrzana (A zostaje)
lustro A wzgledem YZ dodaj                               # A + jego odbicie, w miejscu
b = wstaw "plik.bryla" PARAM=wartość ...                 # albo "plik.step", "plik.stl" (zamknięta siatka), "plik.brep", "plik.fmk" (Foremka: wszystkie widoczne bryły) lub "plik.fmk#Nazwa" (jedna bryła); ścieżka względem pliku modelu
```
`OŚ`: `X`, `Y`, `Z` (przez początek), `Z przez x,y,z` albo dwa punkty `x1,y1,z1 x2,y2,z2`.
Domyślnie operacje `suma/roznica/wspolna/szyk` **zużywają** argumenty (znikają z listy brył); `zachowaj` je zostawia.
`przeciwnie` odwraca kierunek; `symetrycznie` rozkłada długość po obu stronach szkicu.

## Cechy zmieniające istniejącą bryłę (w miejscu)
Nazwa przed `=` jest tu tylko **etykietą cechy** (można jej użyć w regule `z cechy`); bryła zostaje pod swoją nazwą.
```
[etykieta =] wytnij SZKIC przez BRYŁA                    # na wylot, w obu kierunkach
[etykieta =] wytnij SZKIC w BRYŁA o GŁĘBOKOŚĆ [symetrycznie] [przeciwnie]   # w głąb materiału = przeciwnie do normalnej szkicu
[etykieta =] wyciagnij BRYŁA.sciana(REGUŁY) o D            # ściany płaskie wzdłuż normalnej, walcowe wzdłuż promienia (wałek grubszy/cieńszy,
                                                         # otwór węższy/szerszy): D>0 dodaje materiał, D<0 zabiera (też BRYŁA.gora itd.)
[etykieta =] ujednolic BRYŁA [krawedzie(REGUŁY)]         # usuwa krawędzie między ścianami na jednej powierzchni
                                                         # (podział z różnych kroków); bez reguł - cała bryła
b = kopia A [o DX,DY,DZ]                                 # kopia bryły (A zostaje), np. wklejenie w oknie (Ctrl+V)
[etykieta =] odcisnij SZKIC na BRYŁA                     # linie szkicu dzielą ściany bryły, na których leżą (jak „imprint” w Plasticity);
                                                         # kawałek ściany można potem wyciągnąć: wyciagnij BRYŁA.sciana(...) o D
[etykieta =] zaokraglij BRYŁA krawedzie(REGUŁY) r=PROMIEŃ [tylko]   # 'tylko': bez rozciągania na krawędzie styczne
                                                         # (gładki obwód); okno zapisuje zawsze 'tylko'. To samo dla fazuj
[etykieta =] fazuj BRYŁA krawedzie(REGUŁY) d=WYMIAR
[etykieta =] skorupa BRYŁA grubosc=G [otwarte(REGUŁY ścian)] [nazewnatrz]    # domyślnie do wewnątrz
[etykieta =] przesun BRYŁA o dx,dy,dz                    # albo o X=.. Z=..
[etykieta =] obroc BRYŁA wokol OŚ kat=KĄT               # obrót bryły (gdy pierwszy argument jest bryłą, nie szkicem)
wynik A B                                                # które bryły są wynikiem (eksport, wstaw); domyślnie wszystkie
```
Wynik cięcia/sumy musi być **jedną bryłą** (styk samą krawędzią lub rozcięcie na kawałki to błąd). Jeśli to zamierzone: słowo `rozlaczne`.
`szyk` i `wstaw` wielu brył tworzą zespoły z założenia.

## Wybór krawędzi i ścian - tylko regułami geometrycznymi (nigdy numerem)
Reguły rozdziela się przecinkami i obowiązują **razem** (AND). Średnik rozdziela **grupy** reguł: element pasuje, gdy pasuje do którejkolwiek grupy (OR),
np. `krawedzie(rownolegle Z, x=16, y=0; okragle, promien=5, z=30)`. Reguła lub grupa, która nic nie wybiera, to **błąd** (nie "cokolwiek").
| reguła | krawędzie | ściany |
|---|---|---|
| `wszystkie` | tak | tak |
| `rownolegle X/Y/Z`, `prostopadle X/Y/Z` | proste równoległe / prostopadłe do osi | - |
| `normalna Z`, `normalna +Z`, `normalna -Z` | - | ściany płaskie o danej normalnej |
| `okragle` / `proste` / `luki` | rodzaj krzywej | - |
| `plaskie` / `walcowe` | - | rodzaj powierzchni |
| `promien=R` | okręgi/łuki o promieniu R | walce/kule o promieniu R |
| `z=W`, `z>W`, `z<W`, `z>=W`, `z<=W` (też `x`, `y`) | cały element w danym położeniu (obwiednia) | j.w. |
| `wewnatrz x1,y1,z1 x2,y2,z2` | obwiednia elementu w prostopadłościanie | j.w. |
| `zawiera x,y,z` | - | ściana, na której leży punkt (kawałek ściany podzielonej odciśnięciem; okno daje punkt wewnątrz kawałka) |
| `na BRYŁA.gora` / `na BRYŁA.sciana(...)` | leży na tej ścianie albo na niej kończy się (np. pionowe krawędzie narożnika górnej ściany) | to ta ściana |
| `z cechy NAZWA` (też `powstale z cechy NAZWA`) | powstała lub została zmieniona w cesze NAZWA | j.w. |

`z cechy` opiera się na historii operacji OpenCASCADE (Modified/Generated), więc przeżywa zmianę parametrów i liczby elementów.
Przykłady:
```
zaokraglij plyta krawedzie(rownolegle Z, na plyta.gora) r=20
zaokraglij plyta krawedzie(z cechy otwory, okragle, z=20) r=2
skorupa pudelko grubosc=4 otwarte(na pudelko.gora)
```

## Kontrola poprawności (po każdej cesze)
Wynik odrzucany z komunikatem po polsku, gdy: kontrola BRepCheck nie przechodzi (np. za duży promień zaokrąglenia),
powłoka nie jest zamknięta, wynik jest pusty, objętość <= 0, wynik składa się z kilku rozłącznych brył (bez `rozlaczne`),
wymiar jest zerowy lub ujemny (wykrywane przed wywołaniem OpenCASCADE), reguła nic nie wybrała, nazwa nie istnieje lub jest użyta drugi raz.
Limit czasu jednej cechy: 30 s (`--limit`); operacje logiczne są przerywane, a gdy cecha nie reaguje na przerwanie (np. zaokrąglenie),
`bryly` kończy się awaryjnie po `2×limit+5 s` z komunikatem (kod wyjścia 3).

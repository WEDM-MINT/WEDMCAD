# WEDMCAD

Parametryczny CAD 3D dla Linuksa i Windowsa, w którym model można rysować myszą albo opisać słowami agentowi AI. Program i opis powstają z pomocą agenta AI.

![Okno programu](docs/zrzuty/okno.png)

## Co to jest

- Model to zwykły plik tekstowy `.bryla`: parametry ze wzorami, szkice i kolejne kroki. Można go czytać, poprawiać ręcznie i porównywać w git.
- Okno, agent AI i terminal pracują na tym samym pliku. Zapisuje się tylko model, który przebudował się bez błędu, a poprzednia wersja zostaje w folderze `.historia`.
- Bryły liczy OpenCASCADE, ten sam silnik, którego używa FreeCAD.

```
bok = 40
szkic s1 na XY: prostokat 0,0 60,bok
klocek = wyciagnij s1 o 25
zaokraglij klocek krawedzie(rownolegle Z) r=5
```

Cały język opisuje [docs/FORMAT.md](docs/FORMAT.md).

## Co potrafi

- szkice: polilinia, prostokąt, okrąg, z przyciąganiem do punktów;
- wyciąganie, wycinanie, obrót profilu, przeciąganie po ścieżce, przejścia między profilami, szyki, lustro, skorupa, zaokrąglenia i fazy;
- zmiana ścian i krawędzi myszą, wymiary do wpisania na modelu, miarka, przekrój;
- zaznaczenie elementu i zostawienie przy nim notatki dla agenta;
- wczytywanie STEP, STL, BREP i plików Foremki (`.fmk`), zapis do STEP i STL;
- rysunki PDF, DWG i DXF jako podkład;
- manipulator 3Dconnexion SpaceMouse;
- wysłanie modelu do OrcaSlicera.

| Przekrój | Zaznaczona ściana |
| --- | --- |
| ![Przekrój](docs/zrzuty/przekroj.png) | ![Zaznaczona ściana](docs/zrzuty/sciana.png) |

## Ograniczenia

- Program powstał i jest używany na Linux Mint 22 (baza Ubuntu 24.04). Wersja dla Windowsa jest nowa i mniej sprawdzona; manipulator SpaceMouse działa na razie tylko na Linuksie.
- Okno, język modelu i komunikaty są tylko po polsku.
- To wczesna wersja, rozwijana dla własnych potrzeb. Ważne modele zapisuj też do STEP.
- Nie ma rysunków wykonawczych (rzutów z wymiarami na arkuszu).
- W tej publicznej wersji ruch widoku z manipulatora SpaceMouse jest napisany od nowa i nie był jeszcze sprawdzony na urządzeniu.

## Windows 10 i 11 (64-bitowy)

1. Pobierz `WEDMCAD_0.1.1_windows_x86_64.zip` z działu [Releases](https://github.com/WEDM-MINT/WEDMCAD/releases) i rozpakuj cały folder.
2. Uruchom `wedmcad.exe`. Program nie ma podpisu cyfrowego, więc Windows może pokazać ostrzeżenie SmartScreen.
3. Rysunki PDF wymagają programu Poppler: pobierz ZIP z [poppler-windows](https://github.com/oschwartz10612/poppler-windows/releases) i rozpakuj go do folderu `poppler` obok `wedmcad.exe`.

Wersję dla Windowsa buduje się na Linuksie: skrypty `windows/zbuduj_occt.sh` (OpenCASCADE 7.6.3) i `windows/srodowisko_windows.sh`.

## Linux: gotowy program (bez budowania)

1. Pobierz `WEDMCAD_0.1.1_linux_x86_64.tar.gz` z działu [Releases](https://github.com/WEDM-MINT/WEDMCAD/releases) i rozpakuj cały folder.
2. Doinstaluj okna wyboru pliku i obsługę PDF:

   ```bash
   sudo apt install zenity poppler-utils
   ```

3. Uruchom plik `wedmcad` z rozpakowanego folderu.

Paczka działa na Ubuntu 24.04, Linux Mint 22 i nowszych systemach (glibc 2.39 lub nowsza). OpenCASCADE jest w środku.

## Budowanie ze źródeł (Ubuntu 24.04, Linux Mint 22)

1. Pakiety systemowe:

   ```bash
   sudo apt install build-essential git libocct-foundation-dev libocct-modeling-data-dev libocct-modeling-algorithms-dev libocct-data-exchange-dev zenity poppler-utils
   ```

   `zenity` pokazuje okna wyboru pliku, a `poppler-utils` obsługuje obrazy z PDF. Potrzebny jest OpenCASCADE 7.6 (taki jest w tych systemach), z innymi wersjami program nie był sprawdzany.

2. Rust ze strony [rustup.rs](https://rustup.rs).

3. Pobranie i budowanie (pierwszy raz trwa kilka minut i wymaga internetu):

   ```bash
   git clone https://github.com/WEDM-MINT/WEDMCAD.git
   cd WEDMCAD
   ./buduj.sh
   ```

4. Uruchomienie:

   ```bash
   ./target/release/wedmcad
   ./target/release/wedmcad przyklady/08_tarcza_pochylenie_szyk_kolowy.bryla
   ```

Nowe modele trafiają do `~/WEDMCAD_MODELE`. Inny folder ustawia zmienna `WEDMCAD_MODELE`.

SpaceMouse: skopiuj `70-3dconnexion-hidraw.rules` do `/etc/udev/rules.d/`, potem odłącz i podłącz urządzenie.

## Agent AI i własny model

WEDMCAD nie ma własnego modelu AI i nie pyta o hasła ani klucze. Uruchamia program agenta, który masz na komputerze i w którym sam się logujesz. Bez agenta też można rysować i zmieniać model.

Nad polem wiadomości, po prawej stronie okna, jest przycisk z nazwą agenta:

![Wybór agenta i modelu](docs/zrzuty/agent.png)

| Agent | Jak działa |
| --- | --- |
| [Claude Code](https://code.claude.com/docs) | domyślny; potrzebne własne konto Claude |
| [OpenCode](https://opencode.ai) | wielu dostawców (między innymi OpenAI, GitHub Copilot, klucze API) i modele lokalne; lista modeli pochodzi z Twojego konta |

1. Windows: kliknij "Zainstaluj i zaloguj" przy nazwie agenta. WEDMCAD pobierze go ze strony producenta i otworzy logowanie. Linux: zainstaluj agenta według instrukcji na jego stronie.
2. Gdy agent już jest, konto dodasz przyciskiem "Dodaj konto..." przy jego nazwie.
3. Otwórz listę ponownie i wybierz model.

Agent uruchomiony z okna dostaje tylko narzędzia WEDMCAD, bez poleceń systemowych i edycji innych plików. Treść rozmowy i opis modelu trafiają do dostawcy, którego wybierzesz, a koszty i limity zależą od Twojego konta.

Z własnej konsoli można też używać innych agentów przez serwer MCP. Polecenie `wedmcad podlacz` pokazuje, których agentów znalazł, i dopisuje WEDMCAD do ich konfiguracji.

### Zanim użyjesz swojej subskrypcji

Każdy dostawca ma własne zasady używania konta w innych programach i mogą się one zmieniać. Sprawdź je, zanim się zalogujesz.

- **Google:** [warunki Gemini CLI](https://geminicli.com/docs/resources/tos-privacy/) zabraniają używania jego logowania w obcych programach, dlatego Gemini CLI nie ma w oknie rozmowy.
- **Anthropic:** WEDMCAD uruchamia niezmieniony program Claude Code, zainstalowany i zalogowany przez użytkownika. [Zasady Anthropic](https://code.claude.com/docs/en/legal-and-compliance) nie opisują wprost takiego przypadku.

To mój opis, nie porada prawna. Obowiązuje treść warunków na stronach dostawców.

## Polecenia w terminalu

```bash
wedmcad sprawdz MODEL.bryla                 # przebudowa i raport
wedmcad eksport MODEL.bryla WYNIK.step      # albo WYNIK.stl
wedmcad ustaw   MODEL.bryla bok=50          # zmiana parametru
wedmcad --pomoc                             # wszystkie polecenia
```

## Co jest w środku

| Folder | Zawartość |
| --- | --- |
| `apps/wedmcad` | program: polecenia terminala i serwer MCP |
| `crates/model` | język `.bryla` i przebudowa modelu |
| `crates/occt` | połączenie z OpenCASCADE (C++) |
| `crates/podglad` | okno 3D (egui) |
| `crates/projekt` | notatki, wersje, agenci AI |
| `crates/podklad` | odczyt PDF, DWG i DXF |
| `przyklady` | przykładowe modele |
| `docs` | język modelu i opis biblioteki |

Testy: `./testy.sh`.

## Licencja

Kod WEDMCAD jest na licencji MIT, plik [LICENSE](LICENSE). Biblioteki mają własne licencje, między innymi OpenCASCADE (LGPL 2.1 z wyjątkiem) i acadrust (MPL 2.0).

Nazwy innych programów należą do ich właścicieli. WEDMCAD nie jest z nimi związany.

# API biblioteki `model` (dla okna podglądu i innych programów)

```rust
use model::{Model, Opcje, przebuduj};

let m = Model::z_pliku(Path::new("most.bryla"))?;            // albo Model::z_tekstu(&str)
let opc = Opcje {
    siatka: Some((0.1, 0.3)),                                 // (dokładność liniowa mm, kąt rad) -> trójkąty i krawędzie
    katalog: "katalog/modelu".into(),                         // dla ścieżek w `wstaw`
    ..Opcje::default()                                        // limit_s = 30
};
let w: Wynik = przebuduj(&m, &opc);                           // nigdy nie panikuje i nie wiesza się (limit czasu); błędy w w.bledy
```

## `przebuduj(&Model, &Opcje) -> Wynik`
Wykonuje cechy po kolei, po każdej kontrola BRepCheck. Zatrzymuje się na pierwszej cesze z błędem; wcześniejsze bryły zostają w `Wynik`.
Wywołania są serializowane wewnętrznie (blokada globalna) - można wołać z wątku okna.

```rust
pub struct Wynik {
    pub bryly: Vec<Bryla>,            // bryły wynikowe (po `wynik ...` albo wszystkie)
    pub cechy: Vec<RaportCechy>,      // każda cecha: ok/błąd, komunikat, czas, objętość, pole, środek, obwiednia
    pub bledy: Vec<BladPrzebudowy>,   // { linia, cecha, komunikat } — składniowe i z przebudowy, posortowane po linii
    pub parametry: Vec<ParametrWart>, // { nazwa, wyrazenie, wartosc, linia }
    pub czas_ms: f64,
    pub ksztalty: Vec<(String, occt::Ksztalt)>, // uchwyty OCCT (eksport STEP/STL, zapytania)
}
pub struct Bryla {
    pub nazwa: String,
    pub objetosc: f64, pub pole: f64,                       // mm3, mm2
    pub srodek_masy: [f64; 3], pub obwiednia_min: [f64; 3], pub obwiednia_max: [f64; 3],
    pub liczba_scian: usize, pub liczba_bryl: usize,
    // tylko gdy Opcje.siatka = Some(..):
    pub wierzcholki: Vec<f32>,        // x,y,z płasko (wierzchołki nie są współdzielone między ścianami)
    pub normalne: Vec<f32>,           // tyle samo co wierzchołków (gładkie w obrębie ściany)
    pub trojkaty: Vec<u32>,           // trójki indeksów wierzchołków (wierzchołek i = wierzcholki[3i..3i+3]), zwrot zewnętrzny
    pub krawedzie_punkty: Vec<f32>,   // punkty polilinii krawędzi, x,y,z płasko
    pub krawedzie_poczatki: Vec<u32>, // indeksy PUNKTÓW początków polilinii; ostatni wpis = liczba punktów (n+1 wpisów)
}
```
Krawędź k to punkty `krawedzie_poczatki[k] .. krawedzie_poczatki[k+1]` (indeksy punktów, nie floatów).

Pomocnicze: `Wynik::ok()`, `Wynik::do_json(z_siatka)`, `Wynik::zapisz_step(&str)`, `Wynik::zapisz_stl(&str, dokladnosc)`,
`Model::parametry(&[(nazwa, wartość)])`, `Model::ustaw_parametr("L", "30 m")` (zmienia tekst źródłowy, zachowuje komentarze),
`Model.bledy_skladni` (składnia sprawdzana bez przebudowy), `model::straznik::uruchom(limit, json)` (twardy limit dla programów CLI).

## Siatka z konsoli
`wedmcad siatka model.bryla --json [--dokladnosc MM]` zwraca ten sam `Wynik` jako JSON:
`{"ok":true,"czas_ms":..,"parametry":[..],"cechy":[..],"bryly":[{"nazwa":..,"trojkaty":[..],"wierzcholki":[..],...}],"bledy":[]}`.

## Warstwa `occt`
`occt::Ksztalt` - bezpieczne API nad OpenCASCADE 7.6 (wyjątki C++ łapane po stronie C++, błąd = `Err(String)`):
`profil`, `sciezka`, `wyciagnij`, `wyciagnij_pochylo`, `obroc_profil`, `przeciagnij`, `przejscie`, `logika` (wiele narzędzi naraz),
`zaokraglij`, `skorupa`, `przeksztalc`, `lustro`, `szyk`, `kontrola`, `krawedzie`/`sciany` (informacje geometryczne + tagi historii),
`siatka`, `zapisz_step`, `zapisz_stl`, `wczytaj_step`; `occt::ustaw_limit(sekundy)` - limit czasu operacji logicznych w bieżącym wątku.

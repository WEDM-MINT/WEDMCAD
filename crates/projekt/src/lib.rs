//! Pliki wokol modelu `.bryla`, wspolne dla okna i serwera MCP (bez OpenCASCADE i bez interfejsu):
//! - `kroki`   - kroki modelu w tekscie (kolumna historii: zmien, usun, przenies),
//! - `opis_kroku` - krok do kolumny historii: ikona, nazwa, pola wartosci do zmiany,
//! - `wersje`  - kopie poprzednich wersji (cofanie),
//! - `elementy` - zaznaczone sciany i krawedzie (opis dla okna, notatek i agenta),
//! - `reguly`  - regula wyboru dla zaznaczonych elementow (zapis kroku z okna),
//! - `szkice`  - narysowane elementy szkicu (przesun, wymiary, usun),
//! - `notatki` - notatki uzytkownika na elementach modelu (`model.notatki.json`),
//! - `obrazy`  - obrazy i strony PDF wstawione do widoku jako podklad (`model.obrazy.json`),
//! - `json_obok` - wspolny odczyt i zapis malych plikow JSON (uszkodzony plik = blad i kopia, nie cicha pustka),
//! - `agent`   - uruchamianie agenta z okna (tylko z narzedziami MCP WEDMCAD),
//! - `acp`     - rozmowa z dowolnym agentem przez Agent Client Protocol (#23),
//! - `ustawienia` - ustawienia programu (przyciski manipulatora, pozniej skroty),
//! - `miejsca` - katalog modeli, ostatni model, znacznik otwartego okna,
//! - `system`  - wszystko, co zalezy od systemu (Linux, Windows),
//! - `proces`  - podprocesy `wedmcad` z limitem czasu (MCP, agent).
pub mod acp;
pub mod agent;
pub mod agenci;
pub mod elementy;
pub mod json_obok;
pub mod kroki;
pub mod miejsca;
pub mod notatki;
pub mod obrazy;
pub mod kontury;
pub mod linie;
pub mod izolinie;
pub mod opis_kroku;
pub mod reguly;
pub mod proces;
pub mod przycinanie;
pub mod skroty;
pub mod system;
pub mod szkice;
pub mod ustawienia;
pub mod wersje;
pub mod zapis;
pub mod wymiar_bryly;
pub mod wyglad;

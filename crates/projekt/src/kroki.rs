//! Kroki modelu (kolumna historii) wprost z tekstu `.bryla`: kazda instrukcja razem z liniami kontynuacji
//! (wciecie, `\`) i komentarzami tuz nad nia. Usuwanie, przesuwanie i zmiana kroku dzialaja na tekscie,
//! reszta pliku (komentarze, puste linie) zostaje bez zmian. Czysty tekst - bez plikow i bez OpenCASCADE.

#[derive(Clone, Debug, PartialEq)]
pub enum Rodzaj { Parametr, Szkic, Cecha }

#[derive(Clone, Debug)]
pub struct Krok {
    /// pierwsza linia komentarza nad krokiem (albo sam krok), indeks od 0
    pub od_kom: usize,
    /// pierwsza linia instrukcji (od 0); numer linii w raporcie = od + 1
    pub od: usize,
    /// za ostatnia linia (wylacznie)
    pub do_: usize,
    /// tekst instrukcji (linie fizyczne, bez komentarzy nad)
    pub tekst: String,
    pub komentarz: String,
    pub rodzaj: Rodzaj,
}

use crate::opis_kroku::CECHY;

fn bez_ogonków(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'ą' => 'a', 'ć' => 'c', 'ę' => 'e', 'ł' => 'l', 'ń' => 'n', 'ó' => 'o', 'ś' => 's', 'ź' | 'ż' => 'z', x => x }).collect()
}

fn rodzaj(t: &str) -> Rodzaj {
    let s = bez_ogonków(t);
    let pierwsze = s.split_whitespace().next().unwrap_or("");
    if pierwsze == "szkic" || pierwsze == "sciezka" { return Rodzaj::Szkic; }
    if CECHY.contains(&pierwsze) || pierwsze == "bryla" { return Rodzaj::Cecha; }
    if let Some((_, prawa)) = s.split_once('=') {
        let p = prawa.split_whitespace().next().unwrap_or("");
        if CECHY.contains(&p) { return Rodzaj::Cecha; }
        return Rodzaj::Parametr;
    }
    Rodzaj::Cecha
}

fn komentarz_lub_pusta(l: &str) -> bool { let t = l.trim(); t.is_empty() || t.starts_with('#') }

pub fn kroki(src: &str) -> Vec<Krok> {
    let linie: Vec<&str> = src.lines().collect();
    let mut out = vec![];
    let mut i = 0;
    while i < linie.len() {
        let l = linie[i];
        if komentarz_lub_pusta(l) || l.starts_with(' ') || l.starts_with('\t') { i += 1; continue; }
        let od = i;
        let mut j = i + 1;
        let mut kont = l.trim_end().ends_with('\\');
        while j < linie.len() {
            let n = linie[j];
            let wciete = (n.starts_with(' ') || n.starts_with('\t')) && !n.trim().is_empty() && !n.trim_start().starts_with('#');
            if kont || wciete { kont = n.trim_end().ends_with('\\'); j += 1; } else { break; }
        }
        // komentarze tuz nad krokiem (bez pustej linii pomiedzy)
        let mut k = od;
        while k > 0 && linie[k - 1].trim_start().starts_with('#') && !linie[k - 1].starts_with(' ') { k -= 1; }
        let k = k.max(out.last().map(|p: &Krok| p.do_).unwrap_or(0));
        let komentarz = linie[k..od].iter().map(|x| x.trim_start_matches('#').trim()).collect::<Vec<_>>().join(" ");
        let tekst = linie[od..j].join("\n");
        out.push(Krok { od_kom: k, od, do_: j, rodzaj: rodzaj(&tekst), tekst, komentarz });
        i = j;
    }
    out
}

fn sklej(linie: &[String], konczy_nowa: bool) -> String {
    let mut s = linie.join("\n");
    if konczy_nowa && !s.is_empty() { s.push('\n'); }
    s
}

fn linie(src: &str) -> Vec<String> { src.lines().map(|x| x.to_string()).collect() }

/// Usuwa krok razem z komentarzem nad nim.
pub fn usun(src: &str, nr: usize) -> String {
    let k = kroki(src);
    let mut l = linie(src);
    if let Some(x) = k.get(nr) { l.drain(x.od_kom..x.do_); }
    sklej(&l, src.ends_with('\n'))
}

/// Zastepuje tekst instrukcji (komentarz nad nia zostaje).
pub fn zmien(src: &str, nr: usize, nowy: &str) -> String {
    let k = kroki(src);
    let mut l = linie(src);
    if let Some(x) = k.get(nr) {
        let nowe: Vec<String> = nowy.trim_end().lines().map(|x| x.to_string()).collect();
        l.splice(x.od..x.do_, nowe);
    }
    sklej(&l, src.ends_with('\n'))
}

/// Przenosi krok `z` tak, by stal przed krokiem `przed` (== liczba krokow: na koniec).
pub fn przenies(src: &str, z: usize, przed: usize) -> String {
    let k = kroki(src);
    if z >= k.len() || przed > k.len() || przed == z || przed == z + 1 { return src.to_string(); }
    let mut l = linie(src);
    let blok: Vec<String> = l[k[z].od_kom..k[z].do_].to_vec();
    let cel = if przed == k.len() { k[k.len() - 1].do_ } else { k[przed].od_kom };
    let (a, b) = (k[z].od_kom, k[z].do_);
    if cel > a {
        let cel = cel - (b - a);
        l.drain(a..b);
        l.splice(cel..cel, blok);
    } else {
        l.drain(a..b);
        l.splice(cel..cel, blok);
    }
    sklej(&l, src.ends_with('\n'))
}

#[cfg(test)]
mod testy {
    use super::*;
    const M: &str = "a = 5\n# plyta\nszkic s na XY: prostokat 0,0 a,a\np = wyciagnij s o 2\n\n# zaokraglenie\nzaokraglij p krawedzie(rownolegle Z) \\\n   r=1\n";

    #[test]
    fn podzial_na_kroki() {
        let k = kroki(M);
        assert_eq!(k.len(), 4);
        assert_eq!(k[0].rodzaj, Rodzaj::Parametr);
        assert_eq!(k[1].rodzaj, Rodzaj::Szkic);
        assert_eq!(k[1].komentarz, "plyta");
        assert_eq!(k[2].rodzaj, Rodzaj::Cecha);
        assert_eq!(k[3].od, 6);
        assert_eq!(k[3].do_, 8);
    }

    /// #14: cechy z przypisaniem nazwy (`X = kopia Y` itd.) to cechy, nie parametry.
    #[test]
    fn cechy_z_nazwa_nie_sa_parametrami() {
        for t in ["Druk_Klapka = kopia Klapka", "lej = loft s1 s2", "b = ujednolic a", "c = odcisnij s na a"] {
            assert_eq!(kroki(t)[0].rodzaj, Rodzaj::Cecha, "{t}");
        }
        assert_eq!(kroki("h = L/20")[0].rodzaj, Rodzaj::Parametr);
    }

    #[test]
    fn usun_i_przenies() {
        let u = usun(M, 3);
        assert!(!u.contains("zaokraglij") && !u.contains("# zaokraglenie"));
        let p = przenies(M, 0, 3);
        let k = kroki(&p);
        assert!(k[2].tekst.starts_with("a = 5"));
        assert!(k[3].tekst.starts_with("zaokraglij"));
        let w = przenies(&p, 2, 0);
        assert_eq!(w, M);
        let z = zmien(M, 0, "a = 7");
        assert!(z.starts_with("a = 7\n# plyta"));
    }
}

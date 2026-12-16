//! Linie rysunku jako powierzchnia (prosba uzytkownika 01.12: "chce miec mozliwosc wyciagania linii takich, jakie one
//! sa" - relief / stempel z kolorowanki). Ciemnosc pogrubiona o `r` px (kreska 1-2 px jest za cienka do druku), kazda
//! izolinia na progu = jeden kontur; model sklada je po parzystosci zagniezdzenia (kreska w dziurze innej = znow bryla).
use crate::izolinie::{izolinie, minimum};
use crate::kontury::{pole, uprosc, Kontur, PROG};

/// Kreski rysunku: (obrys, otwory) dla kazdej spojnej kreski, od najwiekszej. `r` - pogrubienie [px].
pub fn linie(jasn: &[u8], szer: u32, wys: u32, r: usize) -> Vec<(Kontur, Vec<Kontur>)> {
    let (w, h) = (szer as usize, wys as usize);
    if w < 3 || h < 3 || jasn.len() < w * h { return vec![]; }
    // ciemnosc pogrubiona minimum w oknie (zostaje wygladzenie krawedzi), izolinia na progu - kontury gladkie, nie stykaja sie
    let f: Vec<f32> = jasn[..w * h].iter().map(|&v| v as f32).collect();
    let f: Vec<f32> = minimum(&f, w, h, r).into_iter().map(|v| 255.0 - v).collect();
    let petle = izolinie(&f, w, h, 255.0 - PROG as f32 + 0.5);
    // kropki i szum JPEG pomijane (takze male dziurki); model sklada reszte po parzystosci zagniezdzenia
    let min = ((w * h) as f64 * 1e-5).max(((2 * r + 1) * (2 * r + 1)) as f64).max(12.0);
    // samo delikatne upraszczanie (bez okregow i prostowania - kreski leza blisko siebie i nie moga sie przeciac);
    // gdy uproszczona petla przecina sama siebie, zostaje pelna
    let mut l: Vec<(f64, Kontur)> = petle.iter().filter(|p| pole(p).abs() >= min).map(|p| {
        let u = uprosc(p, 1.0);
        let punkty = if u.len() >= 3 && !samoprzeciecie(&u) { u } else { p.clone() };
        (pole(p).abs(), Kontur { punkty, okrag: None })
    }).collect();
    l.sort_by(|a, b| b.0.total_cmp(&a.0));
    l.into_iter().map(|(_, k)| (k, vec![])).collect()
}

/// Czy zamknieta lamana przecina sama siebie (sprawdzenie odcinkow niesasiadujacych, z wstepnym odrzuceniem po obwiedni).
pub fn samoprzeciecie(p: &[[f64; 2]]) -> bool {
    let n = p.len();
    let przec = |a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]| {
        let o = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
        let (d1, d2, d3, d4) = (o(a, b, c), o(a, b, d), o(c, d, a), o(c, d, b));
        (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0)
    };
    for i in 0..n {
        let (a, b) = (p[i], p[(i + 1) % n]);
        let (ax0, ax1, ay0, ay1) = (a[0].min(b[0]), a[0].max(b[0]), a[1].min(b[1]), a[1].max(b[1]));
        for j in i + 2..n {
            if i == 0 && j == n - 1 { continue; }
            let (c, d) = (p[j], p[(j + 1) % n]);
            if c[0].max(d[0]) < ax0 || c[0].min(d[0]) > ax1 || c[1].max(d[1]) < ay0 || c[1].min(d[1]) > ay1 { continue; }
            if przec(a, b, c, d) { return true; }
        }
    }
    false
}

#[cfg(test)]
mod testy {
    #[test]
    fn ramka_i_kreska() {
        // ramka 3 px (dwie petle) i osobna kreska w srodku (jedna)
        let (w, h) = (100u32, 80u32);
        let mut j = vec![255u8; (w * h) as usize];
        for y in 10..70 { for x in 10..90 {
            let ramka = !(13..87).contains(&x) || !(13..67).contains(&y);
            let kreska = (40..60).contains(&x) && (38..41).contains(&y);
            if ramka || kreska { j[(y * w + x) as usize] = 0; }
        } }
        let l = super::linie(&j, w, h, 0);
        assert_eq!(l.len(), 3);
        // pogrubienie o 1 px: kreska 3 -> 5 px
        let l = super::linie(&j, w, h, 1);
        let ys: Vec<f64> = l[2].0.punkty.iter().map(|p| p[1]).collect();
        let g = ys.iter().cloned().fold(0.0, f64::max) - ys.iter().cloned().fold(f64::MAX, f64::min);
        assert!((g - 5.0).abs() < 0.6, "{g}");
    }
}

//! Linie logiczne pliku .bryla: laczenie linii fizycznych (wciecia, '\\'), usuwanie komentarzy.

/// Laczy linie fizyczne w logiczne (wciete = kontynuacja), usuwa komentarze.
pub fn linie_logiczne(src: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = vec![];
    let mut kont_slash = false;
    for (i, raw) in src.lines().enumerate() {
        let nr = i + 1;
        // usun komentarz (poza cudzysłówem)
        let mut s = String::new();
        let mut q: Option<char> = None;
        for c in raw.chars() {
            match q {
                Some(qq) => {
                    s.push(c);
                    if c == qq {
                        q = None;
                    }
                }
                None => {
                    if c == '#' {
                        break;
                    }
                    if c == '"' || c == '\'' {
                        q = Some(c);
                    }
                    s.push(c);
                }
            }
        }
        let trimmed = s.trim_end().to_string();
        if trimmed.trim().is_empty() {
            continue;
        }
        let wciete = trimmed.starts_with(' ') || trimmed.starts_with('\t');
        let (tekst, slash) = match trimmed.strip_suffix('\\') {
            Some(t) => (t.to_string(), true),
            None => (trimmed.clone(), false),
        };
        if (wciete || kont_slash) && !out.is_empty() {
            let l = out.last_mut().unwrap();
            l.1.push(' ');
            l.1.push_str(tekst.trim());
        } else {
            out.push((nr, tekst.trim().to_string()));
        }
        kont_slash = slash;
    }
    out
}

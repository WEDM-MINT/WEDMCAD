//! Zapis podkladu do DXF (crate `dxf`, naglowek R2010 - starsze wersje gubia LWPOLYLINE).
use crate::typy::*;
use dxf::entities::*;
use dxf::enums::AcadVersion;
use dxf::tables::Layer;
use dxf::{Color, Drawing, LwPolylineVertex, Point};
use std::path::Path;

fn aci(k: [u8; 3]) -> u8 {
    let n = acadrust::types::nearest_aci(k[0], k[1], k[2]);
    if n == 0 { 7 } else { n }
}

pub fn zapisz_dxf(p: &Podklad, sciezka: &Path) -> Result<(), String> {
    let mut d = Drawing::new();
    d.header.version = AcadVersion::R2010;
    for w in &p.warstwy {
        let mut l = Layer::default();
        l.name = w.nazwa.clone();
        l.color = Color::from_index(aci(w.kolor));
        l.is_layer_on = w.widoczna;
        d.add_layer(l);
    }
    let pt = |q: &P3| Point::new(q[0], q[1], q[2]);
    for e in &p.elementy {
        let typ = match &e.ksztalt {
            Ksztalt::Linia { a, b } => EntityType::Line(Line::new(pt(a), pt(b))),
            Ksztalt::Okrag { srodek, promien } => { let mut c = Circle::default(); c.center = pt(srodek); c.radius = *promien; EntityType::Circle(c) }
            Ksztalt::Luk { srodek, promien, od, do_ } => {
                let mut a = Arc::default(); a.center = pt(srodek); a.radius = *promien;
                a.start_angle = od.to_degrees().rem_euclid(360.0); a.end_angle = do_.to_degrees().rem_euclid(360.0);
                EntityType::Arc(a)
            }
            Ksztalt::Polilinia { punkty, zamknieta } => lw(punkty, *zamknieta),
            Ksztalt::Krzywa { punkty } => lw(punkty, false),
            Ksztalt::Tekst { pozycja, wysokosc, obrot, tekst, wyr } => {
                let mut t = Text::default();
                t.location = pt(pozycja); t.text_height = *wysokosc; t.rotation = obrot.to_degrees(); t.value = tekst.clone();
                if *wyr != 0 {
                    t.horizontal_text_justification = if *wyr == 1 { dxf::enums::HorizontalTextJustification::Center } else { dxf::enums::HorizontalTextJustification::Right };
                    t.second_alignment_point = pt(pozycja);
                }
                EntityType::Text(t)
            }
        };
        let mut en = Entity::new(typ);
        en.common.layer = p.warstwy[e.warstwa].nazwa.clone();
        if let Some(k) = e.kolor { en.common.color = Color::from_index(aci(k)); }
        d.add_entity(en);
    }
    d.save_file(sciezka.to_string_lossy().as_ref()).map_err(|e| format!("zapis DXF: {e}"))
}

fn lw(punkty: &[P3], zamk: bool) -> EntityType {
    let mut l = LwPolyline::default();
    for q in punkty { l.vertices.push(LwPolylineVertex { x: q[0], y: q[1], ..Default::default() }); }
    l.set_is_closed(zamk);
    EntityType::LwPolyline(l)
}

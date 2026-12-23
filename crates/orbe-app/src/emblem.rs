//! O emblema do Orbe, num quadrado de 60: o aro, as quatro orbitas entrelacadas e o
//! ponto de luz. A mesma geometria serve a entrada, a barra de titulo, a abertura e o
//! icone do programa (`tools/icon` inclui este ficheiro).

use std::fmt::Write;

pub const CENTER: f32 = 30.0;
pub const RING_R: f32 = 27.5;
pub const RING_W: f32 = 3.6;
pub const ORBIT_W: f32 = 2.6;
/// Centro e raios de cada orbita.
pub const ORBITS: [(f32, f32, f32, f32); 4] = [
    (30.0, 19.4, 16.4, 7.4),
    (30.0, 40.6, 16.4, 7.4),
    (19.4, 30.0, 7.4, 16.4),
    (40.6, 30.0, 7.4, 16.4),
];
pub const DOT: (f32, f32) = (41.0, 19.0);
pub const DOT_R: f32 = 4.4;
/// As orbitas param a esta distancia do ponto.
pub const DOT_GAP: f32 = 6.8;

/// Grossuras: a dos desenhos grandes, ou engrossadas para os icones pequenos.
#[derive(Debug, Clone, Copy)]
pub struct Weight {
    pub ring: f32,
    pub orbit: f32,
    pub dot: f32,
    pub gap: f32,
}

pub const NOMINAL: Weight = Weight {
    ring: RING_W,
    orbit: ORBIT_W,
    dot: DOT_R,
    gap: DOT_GAP,
};

/// Os elementos do emblema, a branco, em unidades do quadrado de 60.
pub fn elements(w: Weight) -> String {
    let (x, y) = DOT;
    let mut s = format!(
        r##"<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="60" height="60"><rect width="60" height="60" fill="#fff"/><circle cx="{x}" cy="{y}" r="{}" fill="#000"/></mask><circle cx="{CENTER}" cy="{CENTER}" r="{RING_R}" fill="none" stroke="#fff" stroke-width="{}"/><g mask="url(#m)" fill="none" stroke="#fff" stroke-width="{}">"##,
        w.gap, w.ring, w.orbit
    );
    for (cx, cy, rx, ry) in ORBITS {
        let _ = write!(s, r#"<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}"/>"#);
    }
    let _ = write!(
        s,
        r##"</g><circle cx="{x}" cy="{y}" r="{}" fill="#fff"/>"##,
        w.dot
    );
    s
}

/// O desenho sozinho.
pub fn svg() -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 60">{}</svg>"#,
        elements(NOMINAL)
    )
}

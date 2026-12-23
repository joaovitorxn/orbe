//! Desenhos vetoriais (copiados do mockup) e a sua rasterizacao.

use resvg::{tiny_skia, usvg};

/// Icones de um so tom (usados como mascara): `viewBox="4 4 32 32"`.
macro_rules! glyph {
    ($d:expr) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="4 4 32 32" width="32" height="32"><g fill="none" stroke="#fff" stroke-width="3" stroke-linecap="round" stroke-linejoin="round">"##,
            $d,
            "</g></svg>"
        )
    };
}

/// Aneis do ecra de entrada. O brilho sao tracos largos e tenues (um desfoque
/// verdadeiro custava 0,7 s no arranque).
macro_rules! ring {
    ($d:expr) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 800" width="800" height="800"><g fill="none" stroke="#fff">"##,
            $d,
            "</g></svg>"
        )
    };
}

macro_rules! doc {
    ($view:expr, $d:expr) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox=""##,
            $view,
            r##"">"##,
            $d,
            "</svg>"
        )
    };
}

macro_rules! radial {
    ($stops:expr) => {
        doc!(
            "0 0 100 100",
            concat!(
                r##"<defs><radialGradient id="g">"##,
                $stops,
                r##"</radialGradient></defs><circle cx="50" cy="50" r="50" fill="url(#g)"/>"##
            )
        )
    };
}

/// Bola de gel dos botoes do controle: aro marinho grosso, corpo e luz de cima.
macro_rules! pad {
    ($top:literal, $mid:literal, $low:literal, $d:expr) => {
        doc!(
            "0 0 32 32",
            concat!(
                r##"<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color=""##,
                $top,
                r##""/><stop offset=".5" stop-color=""##,
                $mid,
                r##""/><stop offset="1" stop-color=""##,
                $low,
                r##""/></linearGradient><linearGradient id="l" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".6"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient></defs><circle cx="16" cy="16" r="15.8" fill="#13244f"/><circle cx="16" cy="16" r="12.8" fill="url(#g)"/><ellipse cx="16" cy="9" rx="8.6" ry="5" fill="url(#l)"/>"##,
                $d
            )
        )
    };
}

/// Simbolo colorido sobre a ardosia da PlayStation.
macro_rules! ps {
    ($color:literal, $shape:literal) => {
        pad!(
            "#5b6684",
            "#343d55",
            "#262d42",
            concat!(
                r##"<g fill="none" stroke=""##,
                $color,
                r##"" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round">"##,
                $shape,
                "</g>"
            )
        )
    };
}

/// O emblema, feito uma vez a partir da sua geometria.
static LOGO: std::sync::LazyLock<String> = std::sync::LazyLock::new(crate::emblem::svg);

pub fn svg(name: &str) -> &'static str {
    match name {
        "home" => glyph!(r##"<path d="M11 21 L20 12 L29 21 M14 20 V28 H26 V20"/>"##),
        // O triangulo de jogar, de cantos redondos.
        "launchers" => {
            glyph!(r##"<path d="M15 12 L28.5 20 L15 28 Z" fill="#fff" stroke-width="3.6"/>"##)
        }
        // Roda dentada: oito dentes largos, aro grosso e o furo ao meio.
        "settings" => glyph!(
            r##"<circle cx="20" cy="20" r="6" stroke-width="4.2"/><path d="M20 12 V10 M20 28 V30 M12 20 H10 M28 20 H30 M14.34 14.34 L12.93 12.93 M25.66 25.66 L27.07 27.07 M14.34 25.66 L12.93 27.07 M25.66 14.34 L27.07 12.93" stroke-width="4.4" stroke-linecap="butt"/>"##
        ),
        // Uma prateleira: tres caixas de jogo, a ultima encostada.
        "library" => glyph!(
            r##"<path d="M12.5 12.5 V27.5 M19 12.5 V27.5 M24.5 13.5 L28.5 27" stroke-width="4"/>"##
        ),
        "search" => glyph!(r##"<circle cx="18" cy="18" r="6.5"/><path d="M23 23 L29 29"/>"##),
        "grid" => glyph!(
            r##"<path d="M11 11H17V17H11Z M23 11H29V17H23Z M11 23H17V29H11Z M23 23H29V29H23Z"/>"##
        ),
        "list" => glyph!(r##"<path d="M11 13H29 M11 20H29 M11 27H29"/>"##),
        "plus" => glyph!(r##"<path d="M20 10.5V29.5 M10.5 20H29.5"/>"##),
        "close" => glyph!(r##"<path d="M13.5 13.5 L26.5 26.5 M26.5 13.5 L13.5 26.5"/>"##),
        "sort" => glyph!(
            r##"<path d="M15 11 V29 M10 24 L15 29 L20 24 M25 29 V11 M20 16 L25 11 L30 16"/>"##
        ),
        "left" => glyph!(r##"<path d="M24 11 L15 20 L24 29"/>"##),
        "right" => glyph!(r##"<path d="M16 11 L25 20 L16 29"/>"##),
        "up" => glyph!(r##"<path d="M10.5 25 L20 14 L29.5 25 Z" fill="#fff"/>"##),
        "down" => glyph!(r##"<path d="M10.5 15 L20 26 L29.5 15 Z" fill="#fff"/>"##),
        "updown" => glyph!(
            r##"<path d="M13 17 L20 9 L27 17Z M13 23 L20 31 L27 23Z" fill="#fff" stroke-width="1"/>"##
        ),
        // Os botoes do controle (as letras da Xbox sao escritas por cima).
        "pad-a" => pad!("#58a873", "#2e8049", "#256b3c", ""),
        "pad-b" => pad!("#d0707a", "#b0414a", "#923640", ""),
        "pad-x" => pad!("#638ed0", "#3562ad", "#2a508f", ""),
        "pad-y" => pad!("#c29538", "#9a6c14", "#845a0c", ""),
        "pad-cross" => ps!(
            "#8cb8f4",
            r##"<path d="M10.6 10.6 L21.4 21.4 M21.4 10.6 L10.6 21.4"/>"##
        ),
        "pad-circle" => ps!("#f28c90", r##"<circle cx="16" cy="16" r="6.6"/>"##),
        "pad-square" => ps!("#e8a6d4", r##"<path d="M10.2 10.2 H21.8 V21.8 H10.2 Z"/>"##),
        "pad-triangle" => ps!("#82d8ac", r##"<path d="M16 8.4 L23.6 21.4 H8.4 Z"/>"##),
        // So esquerda e direita acesas.
        "pad-lr" => doc!(
            "0 0 32 32",
            r##"<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8497cc"/><stop offset=".5" stop-color="#46599c"/><stop offset="1" stop-color="#374984"/></linearGradient></defs><path d="M11 2.5 H21 V11 H29.5 V21 H21 V29.5 H11 V21 H2.5 V11 H11 Z" fill="url(#g)" stroke="#13244f" stroke-width="2.8" stroke-linejoin="round"/><g fill="#fff"><path d="M3.5 16 L10 11.5 V20.5 Z M28.5 16 L22 20.5 V11.5 Z"/></g>"##
        ),
        "pad-ud" => doc!(
            "0 0 32 32",
            r##"<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8497cc"/><stop offset=".5" stop-color="#46599c"/><stop offset="1" stop-color="#374984"/></linearGradient></defs><path d="M11 2.5 H21 V11 H29.5 V21 H21 V29.5 H11 V21 H2.5 V11 H11 Z" fill="url(#g)" stroke="#13244f" stroke-width="2.8" stroke-linejoin="round"/><g fill="#fff"><path d="M16 3.5 L20.5 10 H11.5 Z M16 28.5 L11.5 22 H20.5 Z"/></g>"##
        ),
        "pad-dpad" => doc!(
            "0 0 32 32",
            r##"<defs><linearGradient id="g" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8497cc"/><stop offset=".5" stop-color="#46599c"/><stop offset="1" stop-color="#374984"/></linearGradient></defs><path d="M11 2.5 H21 V11 H29.5 V21 H21 V29.5 H11 V21 H2.5 V11 H11 Z" fill="url(#g)" stroke="#13244f" stroke-width="2.8" stroke-linejoin="round"/><g fill="#fff"><path d="M16 5 L19 9 H13 Z M16 27 L13 23 H19 Z M5 16 L9 13 V19 Z M27 16 L23 19 V13 Z"/></g>"##
        ),
        "sound-on" => doc!(
            "0 0 16 16",
            r##"<path d="M2 6H5L9 2.5V13.5L5 10H2Z" fill="#fff"/><path d="M11 5.5Q13 8 11 10.5M12.5 3.5Q15.8 8 12.5 12.5" fill="none" stroke="#fff" stroke-width="1.4" stroke-linecap="round"/>"##
        ),
        "sound-low" => doc!(
            "0 0 16 16",
            r##"<path d="M2 6H5L9 2.5V13.5L5 10H2Z" fill="#fff"/><path d="M11 5.5Q13 8 11 10.5" fill="none" stroke="#fff" stroke-width="1.5" stroke-linecap="round"/>"##
        ),
        "sound-off" => doc!(
            "0 0 16 16",
            r##"<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="16" height="16"><rect width="16" height="16" fill="#fff"/><path d="M1.6 1.6L14.4 14.4" stroke="#000" stroke-width="4.2"/></mask><g mask="url(#m)"><path d="M2 6H5L9 2.5V13.5L5 10H2Z" fill="#fff"/><path d="M11 5.5Q13 8 11 10.5M12.5 3.5Q15.8 8 12.5 12.5" fill="none" stroke="#fff" stroke-width="1.4" stroke-linecap="round"/></g><path d="M2 2L14 14" stroke="#fff" stroke-width="1.8" stroke-linecap="round"/>"##
        ),
        "note-on" => doc!(
            "0 0 16 16",
            r##"<path d="M6 12.4V4L13.5 2.2V10.8" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/><path d="M6 6L13.5 4.2" stroke="#fff" stroke-width="1.7"/><ellipse cx="4.3" cy="12.5" rx="2.4" ry="2" fill="#fff"/><ellipse cx="11.8" cy="11" rx="2.4" ry="2" fill="#fff"/>"##
        ),
        "note-low" => doc!(
            "0 0 16 16",
            r##"<path d="M9 12V2.6Q9.3 5 12 6.2Q14 7.4 12.6 10" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/><ellipse cx="6.8" cy="12.1" rx="2.7" ry="2.3" fill="#fff"/>"##
        ),
        "note-off" => doc!(
            "0 0 16 16",
            r##"<mask id="m" maskUnits="userSpaceOnUse" x="0" y="0" width="16" height="16"><rect width="16" height="16" fill="#fff"/><path d="M1.6 1.6L14.4 14.4" stroke="#000" stroke-width="4.2"/></mask><g mask="url(#m)"><path d="M6 12.4V4L13.5 2.2V10.8" fill="none" stroke="#fff" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/><path d="M6 6L13.5 4.2" stroke="#fff" stroke-width="1.7"/><ellipse cx="4.3" cy="12.5" rx="2.4" ry="2" fill="#fff"/><ellipse cx="11.8" cy="11" rx="2.4" ry="2" fill="#fff"/></g><path d="M2 2L14 14" stroke="#fff" stroke-width="1.8" stroke-linecap="round"/>"##
        ),
        "ring1" => ring!(
            r##"<circle cx="400" cy="400" r="190" stroke-width="11" stroke-dasharray="330 70 500 40 120 134" opacity="0.055"/><circle cx="400" cy="400" r="190" stroke-width="6" stroke-dasharray="330 70 500 40 120 134" opacity="0.099"/><circle cx="400" cy="400" r="176" stroke-width="16" stroke-dasharray="150 955" opacity="0.040"/><circle cx="400" cy="400" r="176" stroke-width="11" stroke-dasharray="150 955" opacity="0.072"/><circle cx="400" cy="400" r="190" stroke-width="2" stroke-dasharray="330 70 500 40 120 134" opacity=".55"/><circle cx="400" cy="400" r="176" stroke-width="7" stroke-dasharray="150 955" opacity=".4"/>"##
        ),
        "ring2" => ring!(
            r##"<circle cx="400" cy="400" r="252" stroke-width="10" opacity="0.035"/><circle cx="400" cy="400" r="252" stroke-width="5" opacity="0.063"/><circle cx="400" cy="400" r="266" stroke-width="19" stroke-dasharray="210 340 60 1061" opacity="0.030"/><circle cx="400" cy="400" r="266" stroke-width="14" stroke-dasharray="210 340 60 1061" opacity="0.054"/><circle cx="400" cy="400" r="252" stroke-width="1" opacity=".35"/><circle cx="400" cy="400" r="266" stroke-width="10" stroke-dasharray="210 340 60 1061" opacity=".3"/><circle cx="400" cy="400" r="300" stroke-width="1.5" stroke-dasharray="2 9" opacity=".5"/>"##
        ),
        "ring3" => ring!(
            r##"<circle cx="400" cy="400" r="128" stroke-width="12" stroke-dasharray="90 40 260 414" opacity="0.060"/><circle cx="400" cy="400" r="128" stroke-width="7" stroke-dasharray="90 40 260 414" opacity="0.108"/><path d="M400 252 V272 M400 528 V548 M252 400 H272 M528 400 H548" stroke-width="12" opacity="0.070"/><path d="M400 252 V272 M400 528 V548 M252 400 H272 M528 400 H548" stroke-width="7" opacity="0.126"/><circle cx="400" cy="400" r="128" stroke-width="3" stroke-dasharray="90 40 260 414" opacity=".6"/><path d="M400 252 V272 M400 528 V548 M252 400 H272 M528 400 H548" stroke-width="3" opacity=".7"/>"##
        ),
        "ring4" => ring!(
            r##"<circle cx="400" cy="400" r="352" stroke-width="10" opacity="0.020"/><circle cx="400" cy="400" r="352" stroke-width="5" opacity="0.036"/><circle cx="400" cy="400" r="352" stroke-width="1" opacity=".2"/>"##
        ),

        // ---- varias cores ----
        "bang" => doc!(
            "-6 -6 82 124",
            r##"<defs><filter id="s" x="-20%" y="-10%" width="150%" height="130%"><feDropShadow dx="3" dy="6" stdDeviation="2" flood-color="#081032" flood-opacity=".45"/></filter></defs><g filter="url(#s)"><g transform="rotate(24 35 56)" fill="#fff" stroke="#17316a" stroke-width="6" stroke-linejoin="round"><path d="M22 10 Q35 -1 48 10 Q52 18 40 70 Q35 76 30 70 Q18 18 22 10Z"/><circle cx="35" cy="94" r="12"/></g></g>"##
        ),
        // Aro, quatro orbitas entrelacadas e o ponto de luz.
        "logo" => &LOGO,
        "orb" => doc!(
            "0 0 32 32",
            r##"<defs><radialGradient id="g" cx=".36" cy=".28" r=".8"><stop offset="0" stop-color="#fff"/><stop offset=".1" stop-color="#fff"/><stop offset=".3" stop-color="#aef0ff"/><stop offset=".62" stop-color="#38b4e0"/><stop offset="1" stop-color="#12598f"/></radialGradient></defs><path d="M16 0A16 16 0 0 1 32 16A16 16 0 0 1 16 32H8A8 8 0 0 1 0 24V16A16 16 0 0 1 16 0Z" fill="#17316a"/><path d="M16 1A15 15 0 0 1 31 16A15 15 0 0 1 16 31H8.5A7.5 7.5 0 0 1 1 23.5V16A15 15 0 0 1 16 1Z" fill="#f4f6f9"/><path d="M16 4A12 12 0 0 1 28 16A12 12 0 0 1 16 28H9A5 5 0 0 1 4 23V16A12 12 0 0 1 16 4Z" fill="url(#g)"/>"##
        ),
        "gem-ok" => doc!(
            "0 0 13 13",
            r##"<defs><radialGradient id="g" cx=".35" cy=".3" r=".65"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#2fae74"/></radialGradient></defs><circle cx="6.5" cy="6.5" r="6" fill="url(#g)" stroke="#0a1430" stroke-opacity=".55"/>"##
        ),
        "gem-warn" => doc!(
            "0 0 13 13",
            r##"<defs><radialGradient id="g" cx=".35" cy=".3" r=".65"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#e8b21c"/></radialGradient></defs><circle cx="6.5" cy="6.5" r="6" fill="url(#g)" stroke="#0a1430" stroke-opacity=".55"/>"##
        ),
        "clockdot" => doc!(
            "0 0 11 11",
            r##"<defs><radialGradient id="g" cx=".35" cy=".3" r=".7"><stop offset="0" stop-color="#fff"/><stop offset=".45" stop-color="#8fe4ff"/><stop offset="1" stop-color="#1d5c92"/></radialGradient></defs><circle cx="5.5" cy="5.5" r="4.5" fill="url(#g)" stroke="#dfe6f2" stroke-width="1.6"/>"##
        ),
        "halo" => radial!(
            r##"<stop offset=".17" stop-color="#d6e0f2" stop-opacity=".42"/><stop offset=".53" stop-color="#c6d4ec" stop-opacity=".3"/><stop offset=".76" stop-color="#beceea" stop-opacity=".08"/><stop offset="1" stop-color="#beceea" stop-opacity="0"/>"##
        ),
        "lens" => doc!(
            "0 0 100 100",
            r##"<defs><radialGradient id="g" gradientUnits="userSpaceOnUse" cx="50" cy="50" r="50" fx="37.5" fy="35"><stop offset=".05" stop-color="#ebf4ff" stop-opacity=".22"/><stop offset=".6" stop-color="#6e8cc4" stop-opacity=".12"/><stop offset=".9" stop-color="#243e76" stop-opacity=".3"/><stop offset="1" stop-color="#e8f2ff" stop-opacity=".7"/></radialGradient></defs><circle cx="50" cy="50" r="50" fill="url(#g)"/>"##
        ),
        "spark" => radial!(
            r##"<stop offset="0" stop-color="#fff"/><stop offset=".3" stop-color="#fff" stop-opacity=".9"/><stop offset=".5" stop-color="#aae1ff" stop-opacity=".35"/><stop offset="1" stop-color="#aae1ff" stop-opacity="0"/>"##
        ),
        "glow" => radial!(
            r##"<stop offset="0" stop-color="#fff" stop-opacity=".75"/><stop offset=".42" stop-color="#c4fffa" stop-opacity=".35"/><stop offset="1" stop-color="#c4fffa" stop-opacity="0"/>"##
        ),
        "haze" => radial!(
            r##"<stop offset="0" stop-color="#a0f0ff" stop-opacity=".34"/><stop offset=".6" stop-color="#a0f0ff" stop-opacity=".12"/><stop offset="1" stop-color="#a0f0ff" stop-opacity="0"/>"##
        ),
        _ => doc!("0 0 1 1", ""),
    }
}

/// Rasteriza a `w`x`h` pixeis, em RGBA com alfa direto.
pub fn raster(name: &str, w: u32, h: u32) -> Option<image::RgbaImage> {
    let marker = crate::pointer::marker_svg(name).or_else(|| crate::brands::svg(name));
    let source = marker.as_deref().unwrap_or_else(|| svg(name));
    let tree = usvg::Tree::from_str(source, &usvg::Options::default()).ok()?;
    let mut pm = tiny_skia::Pixmap::new(w.clamp(1, 4096), h.clamp(1, 4096))?;
    let size = tree.size();
    let t = tiny_skia::Transform::from_scale(
        pm.width() as f32 / size.width(),
        pm.height() as f32 / size.height(),
    );
    resvg::render(&tree, t, &mut pm.as_mut());
    Some(straight(&pm))
}

pub fn straight(pm: &tiny_skia::Pixmap) -> image::RgbaImage {
    let mut out = image::RgbaImage::new(pm.width(), pm.height());
    for (dst, src) in out.pixels_mut().zip(pm.pixels()) {
        let c = src.demultiply();
        dst.0 = [c.red(), c.green(), c.blue(), c.alpha()];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_parses() {
        for name in [
            "home",
            "launchers",
            "settings",
            "search",
            "grid",
            "list",
            "sort",
            "plus",
            "close",
            "left",
            "right",
            "up",
            "down",
            "updown",
            "pad-a",
            "pad-b",
            "pad-x",
            "pad-y",
            "pad-cross",
            "pad-circle",
            "pad-square",
            "pad-triangle",
            "pad-dpad",
            "pad-ud",
            "sound-on",
            "sound-low",
            "sound-off",
            "note-on",
            "note-low",
            "note-off",
            "ring1",
            "ring2",
            "ring3",
            "ring4",
            "bang",
            "logo",
            "orb",
            "gem-ok",
            "gem-warn",
            "clockdot",
            "halo",
            "lens",
            "spark",
            "glow",
            "haze",
        ]
        .into_iter()
        .chain(crate::pointer::Aim::ALL.map(crate::pointer::Aim::name))
        {
            let img = raster(name, 32, 32).expect(name);
            assert!(img.pixels().any(|p| p.0[3] > 0), "{name} vazio");
        }
    }
}

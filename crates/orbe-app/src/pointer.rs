//! O cursor do Orbe: uma bola de vidro laranja esticada numa ponta. O mesmo desenho
//! serve de cursor do rato e de marca do comando ao lado do item com o foco.

use crate::fx::Shape;
use crate::geom::{Rect, rect};
use crate::nav::Kind;

/// Raio da bola, em unidades do desenho.
const R: f32 = 9.5;
/// Do centro da bola ao bico do contorno (o traco e desenhado a volta).
const PATH_TIP: f32 = 21.213;
const RIM: f32 = 2.8;
/// Do centro ao bico visivel, ja com o contorno.
pub const TIP: f32 = PATH_TIP + RIM / 2.0 * PATH_TIP / R;
/// Lado do desenho do cursor do rato; o bico fica em cima a esquerda.
// Com folga para o ressalto depois do clique.
const MOUSE_VIEW: f32 = 36.0;
const MOUSE_CENTER: f32 = 18.0;
/// Lado do desenho da marca, com a bola no meio para caber em qualquer direcao.
const MARK_VIEW: f32 = 52.0;

/// Unidades do palco por unidade do desenho.
const SCALE: f32 = 0.74;
/// Quanto a marca se afasta do item no seu movimento parado.
pub const BOB: f32 = 2.0;

/// Para onde o bico aponta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aim {
    Right,
    Left,
    UpLeft,
    UpRight,
    DownLeft,
    DownRight,
}

impl Aim {
    pub const ALL: [Aim; 6] = [
        Aim::Right,
        Aim::Left,
        Aim::UpLeft,
        Aim::UpRight,
        Aim::DownLeft,
        Aim::DownRight,
    ];

    /// Versor do centro para o bico (o y cresce para baixo).
    pub fn vector(self) -> (f32, f32) {
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        match self {
            Aim::Right => (1.0, 0.0),
            Aim::Left => (-1.0, 0.0),
            Aim::UpLeft => (-D, -D),
            Aim::UpRight => (D, -D),
            Aim::DownLeft => (-D, D),
            Aim::DownRight => (D, D),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Aim::Right => "marker-right",
            Aim::Left => "marker-left",
            Aim::UpLeft => "marker-upleft",
            Aim::UpRight => "marker-upright",
            Aim::DownLeft => "marker-downleft",
            Aim::DownRight => "marker-downright",
        }
    }
}

/// O desenho, com o centro da bola na origem. A luz vem sempre de cima.
fn drawing(aim: Aim, view: &str) -> String {
    let (x, y) = aim.vector();
    let a = y.atan2(x);
    let open = (R / PATH_TIP).acos();
    let at = |angle: f32, d: f32| format!("{:.3} {:.3}", d * angle.cos(), d * angle.sin());
    let path = format!(
        "M{} L{} A{R} {R} 0 1 1 {} Z",
        at(a, PATH_TIP),
        at(a + open, R),
        at(a - open, R)
    );
    format!(
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}">"##,
            r##"<defs><linearGradient id="o" gradientUnits="userSpaceOnUse" x1="0" y1="-11" x2="0" y2="10">"##,
            r##"<stop offset="0" stop-color="#ffdc9c"/><stop offset=".46" stop-color="#f7a12d"/>"##,
            r##"<stop offset=".56" stop-color="#e57c08"/><stop offset="1" stop-color="#ffb24a"/></linearGradient>"##,
            r##"<linearGradient id="h" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".95"/>"##,
            r##"<stop offset="1" stop-color="#fff" stop-opacity=".12"/></linearGradient>"##,
            r##"<filter id="s" x="-30%" y="-30%" width="170%" height="170%">"##,
            r##"<feDropShadow dx=".7" dy="1.3" stdDeviation=".8" flood-color="#050a1c" flood-opacity=".5"/></filter></defs>"##,
            // Fio claro por fora, para o marinho se ver nos fundos escuros. Redondo,
            // para nao passar do bico.
            r##"<g filter="url(#s)"><path d="{path}" fill="none" stroke="#dbe6ff" stroke-opacity=".8" stroke-width="{halo}" stroke-linejoin="round"/>"##,
            r##"<path d="{path}" fill="url(#o)" stroke="#12224c" stroke-width="{rim}"/></g>"##,
            r##"<ellipse cx="0" cy="-3.9" rx="5.6" ry="3.5" fill="url(#h)"/>"##,
            r##"<circle cx="-2.6" cy="-4.6" r="1.35" fill="#fff"/></svg>"##
        ),
        view = view,
        path = path,
        rim = RIM,
        halo = RIM + 1.5,
    )
}

/// A marca pedida pelo nome (`marker-left`...).
pub fn marker_svg(name: &str) -> Option<String> {
    let aim = Aim::ALL.into_iter().find(|a| a.name() == name)?;
    let h = MARK_VIEW / 2.0;
    Some(drawing(aim, &format!("-{h} -{h} {MARK_VIEW} {MARK_VIEW}")))
}

/// Um quadro do cursor do rato. `hot`: sobre algo clicavel, mais vivo e um
/// pouco maior. Tudo se deforma a volta do bico, que nao sai do sitio.
pub fn mouse_svg(shape: Shape, hot: bool) -> String {
    let c = MOUSE_CENTER;
    let svg = drawing(Aim::UpLeft, &format!("-{c} -{c} {MOUSE_VIEW} {MOUSE_VIEW}"));
    let tip = -TIP * std::f32::consts::FRAC_1_SQRT_2;
    let (along, across) = shape.scale();
    let grow = if hot { 1.04 } else { 1.0 };
    let open = format!(
        r##"</defs><g transform="translate({tip} {tip}) rotate(45) scale({} {}) rotate(-45) translate({} {})">"##,
        along * grow,
        across * grow,
        -tip,
        -tip
    );
    let mut svg = svg
        .replacen("</defs>", &open, 1)
        .replace("</svg>", "</g></svg>");
    if hot || shape == Shape::Hold {
        svg = svg
            .replace("#ffdc9c", "#fff0c4")
            .replace("#f7a12d", "#ffb83e")
            .replace("#e57c08", "#f79012")
            .replace(r##"rx="5.6" ry="3.5""##, r##"rx="6.6" ry="4.3""##);
    }
    svg
}

/// O pixel ativo de um cursor com `side` pixeis de lado: o bico.
pub fn hotspot(side: u32) -> (u32, u32) {
    let tip = MOUSE_CENTER - TIP * std::f32::consts::FRAC_1_SQRT_2;
    let p = (tip * side as f32 / MOUSE_VIEW).round().max(0.0) as u32;
    (p, p)
}

/// Lado do cursor do rato para o DPI e a escala da interface.
pub fn cursor_side(dpi: f32, percent: u8) -> u32 {
    (MOUSE_VIEW * dpi * f32::from(percent) / 100.0)
        .round()
        .clamp(24.0, 128.0) as u32
}

/// Onde fica a marca: o bico (em unidades do palco) e a direcao.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub tip: (f32, f32),
    pub aim: Aim,
}

impl Spot {
    fn center(&self) -> (f32, f32) {
        let (x, y) = self.aim.vector();
        (self.tip.0 - x * TIP * SCALE, self.tip.1 - y * TIP * SCALE)
    }

    /// O retangulo onde se desenha a imagem da marca.
    pub fn image(&self) -> Rect {
        let (x, y) = self.center();
        let side = MARK_VIEW * SCALE;
        rect(x - side / 2.0, y - side / 2.0, side, side)
    }

    /// O que a marca tapa de facto (bola e bico), sem a margem da imagem.
    pub fn cover(&self) -> Rect {
        let (cx, cy) = self.center();
        let r = (R + RIM / 2.0) * SCALE;
        let x0 = (cx - r).min(self.tip.0);
        let y0 = (cy - r).min(self.tip.1);
        rect(
            x0,
            y0,
            (cx + r).max(self.tip.0) - x0,
            (cy + r).max(self.tip.1) - y0,
        )
    }

    fn fits(&self, w: f32, h: f32) -> bool {
        // Conta o recuo do movimento parado.
        let (x, y) = self.aim.vector();
        let still = self.cover();
        let back = still.offset(-x * BOB, -y * BOB);
        [still, back]
            .iter()
            .all(|c| c.x >= 0.0 && c.y >= 0.0 && c.right() <= w && c.bottom() <= h)
    }
}

/// Uma linha comprida (ajuste, lista): a marca vai a esquerda do nome.
fn is_line(r: Rect) -> bool {
    r.h < 40.0 && r.w > 150.0 && r.w > 4.0 * r.h
}

/// A marca ao lado do item, sem lhe tapar o texto nem o valor, e dentro da area.
pub fn place(kind: Kind, r: Rect, w: f32, h: f32) -> Spot {
    let spot = |aim, x, y| Spot { tip: (x, y), aim };
    let side = |y: f32, left: f32, right: f32| {
        vec![
            spot(Aim::Right, r.x + left, y),
            spot(Aim::Left, r.right() - right, y),
        ]
    };
    // Cantos dos botoes: o bico fica na margem, fora do texto.
    let c = (r.h * 0.16).clamp(1.5, 4.0);
    let corners = vec![
        spot(Aim::UpLeft, r.right() - c, r.bottom() - c),
        spot(Aim::UpRight, r.x + c, r.bottom() - c),
        spot(Aim::DownRight, r.x + c, r.y + c),
        spot(Aim::DownLeft, r.right() - c, r.y + c),
    ];
    let mut options = match kind {
        Kind::Tab => {
            let mut v = vec![spot(Aim::Left, r.right() + 1.0, r.cy())];
            v.extend(corners.clone());
            v
        }
        Kind::Nav => side(r.cy(), 9.0, 2.0),
        Kind::Row => side(r.cy(), 4.0, 3.0),
        _ if is_line(r) => side(r.cy(), 4.0, 3.0),
        // Capas e destaques: a meio do lado, por cima do nome.
        // As miniaturas juntas (avatares) ficam so com os cantos: de lado a marca
        // tapava a vizinha.
        _ if r.h >= 40.0 && r.w > 44.0 => side(r.y + r.h * 0.38, 3.0, 3.0),
        _ => Vec::new(),
    };
    options.extend(corners);
    if let Some(&s) = options.iter().find(|s| s.fits(w, h)) {
        return s;
    }
    // Nada cabe inteiro: empurrar o primeiro para dentro.
    let mut s = options[0];
    let c = s.cover();
    s.tip.0 += (-c.x).max(0.0) - (c.right() - w).max(0.0);
    s.tip.1 += (-c.y).max(0.0) - (c.bottom() - h).max(0.0);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: f32 = 853.0;
    const H: f32 = 480.0;

    fn inside(c: Rect) -> bool {
        c.x >= -0.01 && c.y >= -0.01 && c.right() <= W + 0.01 && c.bottom() <= H + 0.01
    }

    #[test]
    fn the_marker_stays_on_screen_and_off_the_text() {
        // (tipo, alvo, caixa do texto)
        let cases = [
            (
                Kind::Tab,
                rect(0.0, 90.0, 190.0, 24.0),
                rect(60.0, 90.0, 110.0, 24.0),
            ),
            (
                Kind::Nav,
                rect(120.0, 110.0, 170.0, 26.0),
                rect(140.0, 110.0, 120.0, 26.0),
            ),
            (
                Kind::Row,
                rect(240.0, 130.0, 500.0, 17.0),
                rect(250.0, 130.0, 480.0, 17.0),
            ),
            (
                Kind::Other,
                rect(232.0, 120.0, 520.0, 24.0),
                rect(242.0, 120.0, 500.0, 24.0),
            ),
            (
                Kind::Other,
                rect(250.0, 200.0, 100.0, 90.0),
                rect(254.0, 268.0, 92.0, 18.0),
            ),
            (
                Kind::Other,
                rect(560.0, 320.0, 90.0, 26.0),
                rect(574.0, 324.0, 62.0, 18.0),
            ),
            // Encostados as bordas.
            (
                Kind::Footer,
                rect(820.0, 450.0, 24.0, 24.0),
                rect(825.0, 455.0, 14.0, 14.0),
            ),
            (
                Kind::Other,
                rect(826.0, 4.0, 22.0, 22.0),
                rect(831.0, 9.0, 12.0, 12.0),
            ),
            (
                Kind::Other,
                rect(2.0, 450.0, 90.0, 26.0),
                rect(16.0, 454.0, 62.0, 18.0),
            ),
        ];
        for (kind, r, text) in cases {
            let s = place(kind, r, W, H);
            assert!(inside(s.cover()), "{r:?} {s:?}");
            assert!(s.cover().intersect(&text).is_empty(), "{r:?} {s:?}");
            // O bico toca no alvo (ou fica a um passo dele).
            assert!(r.inset(-2.0).contains(s.tip.0, s.tip.1), "{r:?} {s:?}");
        }
    }

    #[test]
    fn an_item_with_no_room_still_gets_a_marker_inside() {
        let s = place(Kind::Other, rect(0.0, 0.0, W, H), W, H);
        assert!(inside(s.cover()));
    }

    #[test]
    fn every_frame_keeps_the_tip_on_the_hotspot() {
        for side in [36, 54, 72] {
            for shape in Shape::ALL {
                for hot in [false, true] {
                    let svg = mouse_svg(shape, hot);
                    let tree = resvg::usvg::Tree::from_str(&svg, &Default::default()).unwrap();
                    let mut pm = resvg::tiny_skia::Pixmap::new(side, side).unwrap();
                    let k = side as f32 / MOUSE_VIEW;
                    resvg::render(
                        &tree,
                        resvg::tiny_skia::Transform::from_scale(k, k),
                        &mut pm.as_mut(),
                    );
                    let (x, y) = hotspot(side);
                    let alpha = |x, y| pm.pixel(x, y).map_or(0, |p| p.alpha());
                    let at = format!("{side} {shape:?} {hot}");
                    assert!(alpha(x, y) > 40, "{at}: nada no bico");
                    // Nada a mais de um pixel acima ou a esquerda do bico, e nada
                    // cortado nas outras bordas.
                    for i in 0..side {
                        if x > 1 {
                            assert!(alpha(x - 2, i) < 60, "{at}: coluna antes do bico");
                        }
                        if y > 1 {
                            assert!(alpha(i, y - 2) < 60, "{at}: linha antes do bico");
                        }
                        assert!(alpha(side - 1, i) < 40, "{at}: cortado a direita");
                        assert!(alpha(i, side - 1) < 40, "{at}: cortado em baixo");
                    }
                }
            }
        }
        assert_eq!(cursor_side(1.0, 100), 36);
        assert_eq!(cursor_side(1.5, 100), 54);
        assert_eq!(cursor_side(2.0, 150), 108);
    }
}

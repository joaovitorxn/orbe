//! O contorno do foco: cada alvo declara a sua forma real e o contorno segue-a com a
//! mesma folga e a mesma grossura em todo o lado.

use super::{Op, Style, Ui, rgb, white};
use crate::geom::Rect;

/// Folga entre uma peca solta e o contorno do teclado.
pub const GAP: f32 = 0.5;
/// Orla marinho de cada lado do laranja.
const RIM: f32 = 0.75;
/// A linha laranja.
const LINE: f32 = 3.0;
/// A grossura do contorno.
pub const THICK: f32 = LINE + 2.0 * RIM;
/// Quanto o contorno sai para fora de uma peca solta.
pub const REACH: f32 = GAP + THICK;

const NAVY: u32 = 0x0e1c44;
const ORANGE: u32 = 0xffa42e;

/// A forma de um alvo: o que se ve dele.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub r: Rect,
    /// Cantos: cima-esquerda, cima-direita, baixo-direita, baixo-esquerda.
    pub radius: [f32; 4],
    /// Quando nao e um retangulo (o ecra em perspectiva).
    pub poly: Option<Vec<(f32, f32)>>,
    /// Aro branco ao passar o rato (e com o controle).
    pub halo: bool,
    /// Quanto o contorno sai para fora: `REACH` nas pecas soltas, 0 nas linhas,
    /// onde fica todo por dentro.
    pub reach: f32,
}

impl Shape {
    pub fn corners(r: Rect, radius: [f32; 4]) -> Shape {
        Shape {
            r,
            radius,
            poly: None,
            halo: false,
            reach: REACH,
        }
    }
    pub fn round(r: Rect, radius: f32) -> Shape {
        Shape::corners(r, [radius; 4])
    }
    /// Pontas redondas; num quadrado, um circulo.
    pub fn pill(r: Rect) -> Shape {
        Shape::round(r, r.w.min(r.h) / 2.0)
    }
    /// Um poligono convexo; `r` e a caixa que o envolve.
    pub fn poly(r: Rect, pts: Vec<(f32, f32)>) -> Shape {
        Shape {
            poly: Some(pts),
            ..Shape::round(r, 0.0)
        }
    }
    pub fn halo(mut self) -> Shape {
        self.halo = true;
        self
    }
    /// O contorno sai `reach` para fora da forma, para nao pisar os vizinhos.
    pub fn reach(mut self, reach: f32) -> Shape {
        self.reach = reach;
        self
    }
    /// Contorno por dentro: linhas de listas e menus, encostadas umas as outras.
    pub fn inside(self) -> Shape {
        self.reach(0.0)
    }
    /// A caixa que o contorno do teclado ocupa por fora.
    #[cfg(test)]
    pub fn ringed(&self) -> Rect {
        self.r.inset(-self.reach)
    }
    pub fn offset(mut self, dx: f32, dy: f32) -> Shape {
        self.r = self.r.offset(dx, dy);
        if let Some(pts) = &mut self.poly {
            pts.iter_mut().for_each(|p| *p = (p.0 + dx, p.1 + dy));
        }
        self
    }
}

/// O poligono convexo afastado `d` para fora, lado a lado.
pub fn expand(pts: &[(f32, f32)], d: f32) -> Vec<(f32, f32)> {
    let n = pts.len();
    let area: f32 = (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    let turn = area.signum();
    let normal = |a: (f32, f32), b: (f32, f32)| {
        let (x, y) = (b.0 - a.0, b.1 - a.1);
        let len = x.hypot(y).max(1e-6);
        (turn * y / len, -turn * x / len)
    };
    (0..n)
        .map(|i| {
            let (prev, at, next) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let (a, b) = (normal(prev, at), normal(at, next));
            let k = d / (1.0 + a.0 * b.0 + a.1 * b.1).max(0.1);
            (at.0 + (a.0 + b.0) * k, at.1 + (a.1 + b.1) * k)
        })
        .collect()
}

/// Um aro de `width` cuja borda de fora fica a `out` da forma, sem sair de `stage`.
fn band(ui: &mut Ui, shape: &Shape, out: f32, width: f32, color: gpui::Rgba, stage: Rect) {
    if let Some(pts) = &shape.poly {
        ui.op(Op::Stroke {
            pts: expand(pts, out - width / 2.0),
            width,
            color,
            closed: true,
        });
        return;
    }
    let at = shape.r.inset(-out).intersect(&stage);
    // Um canto reto continua reto.
    let [a, b, c, d] = shape
        .radius
        .map(|r| if r > 0.0 { (r + out).max(0.0) } else { 0.0 });
    ui.quad(
        at,
        Style::default().corners(a, b, c, d).border(width, color),
    );
}

/// O contorno do teclado: laranja com orla marinho, ve-se no claro, no escuro e nas
/// capas. Encostado a borda da janela fica por dentro dela.
pub fn outline(ui: &mut Ui, shape: &Shape, stage: Rect) {
    band(ui, shape, shape.reach, THICK, rgb(NAVY), stage);
    // O laranja fica ao meio da orla, mesmo quando a borda da janela a encosta.
    let inner = stage.inset(RIM);
    band(ui, shape, shape.reach - RIM, LINE, rgb(ORANGE), inner);
}

/// O aro branco com halo escuro, ao passar o rato.
pub fn halo(ui: &mut Ui, shape: &Shape, stage: Rect) {
    let edge = if ui.theme.dark {
        ui.theme.deep
    } else {
        ui.theme.frame
    };
    let out = shape.reach.min(3.0);
    band(ui, shape, out, 3.0, edge, stage);
    band(ui, shape, out - 1.0, 2.0, white(), stage);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::rect;
    use crate::settings::{Mode, Tint};
    use crate::theme::Theme;
    use crate::ui::Face;

    fn rings(shape: &Shape, stage: Rect) -> Vec<(Rect, [f32; 4], f32)> {
        let measure = |_: &str, _: f32, _: Face, _: f32| 0.0;
        let theme = Theme::resolve(Tint::default(), Mode::Light, false);
        let mut ui = Ui::new(stage.w, stage.h, 1.0, "", theme, &measure);
        outline(&mut ui, shape, stage);
        ui.frame.layers[0]
            .ops
            .iter()
            .map(|op| match op {
                Op::Quad(r, s) => (*r, s.radius, s.border.expect("aro").0),
                other => panic!("{other:?}"),
            })
            .collect()
    }

    #[test]
    fn the_ring_keeps_gap_thickness_and_corners_for_every_shape() {
        let stage = rect(0.0, 0.0, 853.0, 480.0);
        let r = rect(100.0, 100.0, 120.0, 40.0);
        for shape in [
            Shape::round(r, 0.0),
            Shape::round(r, 8.0),
            Shape::pill(r),
            Shape::pill(rect(50.0, 50.0, 22.0, 22.0)),
            Shape::corners(r, [0.0, 13.0, 13.0, 0.0]),
        ] {
            let [navy, orange] = rings(&shape, stage)[..] else {
                panic!("dois aros")
            };
            for ((at, radius, width), out) in [(navy, REACH), (orange, REACH - RIM)] {
                assert_eq!(at, shape.r.inset(-out));
                for (got, own) in radius.iter().zip(shape.radius) {
                    let want = if own > 0.0 { own + out } else { 0.0 };
                    assert_eq!(*got, want);
                }
                assert!(width > 0.0);
            }
            // A borda de dentro da orla fica a `GAP` do item.
            assert_eq!(navy.0.inset(navy.2), shape.r.inset(-GAP));
        }
    }

    #[test]
    fn a_tab_against_the_window_edge_keeps_its_ring_on_screen() {
        let stage = rect(0.0, 0.0, 600.0, 340.0);
        let tab = Shape::corners(rect(0.0, 62.0, 128.0, 23.0), [0.0, 13.0, 13.0, 0.0]);
        for (at, radius, _) in rings(&tab, stage) {
            assert!(at.x >= 0.0 && at.right() <= stage.w);
            assert_eq!((radius[0], radius[3]), (0.0, 0.0));
        }
        // Os botoes do rodape cabem na faixa, ate a borda de baixo.
        let button = Shape::pill(rect(560.0, 340.0 - 34.0 + 6.0, 22.0, 22.0));
        let (at, ..) = rings(&button, stage)[0];
        assert_eq!(at, button.r.inset(-REACH));
    }

    #[test]
    fn inside_rings_stay_inside_the_row() {
        let stage = rect(0.0, 0.0, 853.0, 480.0);
        let row = rect(100.0, 100.0, 300.0, 24.0);
        let shape = Shape::round(row, 12.0).inside();
        for (at, radius, width) in rings(&shape, stage) {
            assert!(at.x >= row.x && at.y >= row.y);
            assert!(at.right() <= row.right() && at.bottom() <= row.bottom());
            assert!(width <= THICK && radius[0] <= 12.0);
        }
    }

    #[test]
    fn a_polygon_grows_by_the_same_distance_on_every_side() {
        let square = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0), (0.0, 10.0)];
        assert_eq!(
            expand(&square, 2.0),
            [(-2.0, -2.0), (12.0, -2.0), (12.0, 12.0), (-2.0, 12.0)]
        );
        // O ecra do destaque, em trapezio, nos dois sentidos de percurso.
        let frame: Vec<(f32, f32)> = crate::images::FRAME
            .iter()
            .map(|&(x, y)| (x * 310.0, y * 178.0))
            .collect();
        let mut back = frame.clone();
        back.reverse();
        for pts in [frame, back] {
            let out = expand(&pts, 4.0);
            let n = pts.len();
            for i in 0..n {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                let len = (b.0 - a.0).hypot(b.1 - a.1);
                for p in [out[i], out[(i + 1) % n]] {
                    let dist = ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)).abs() / len;
                    assert!((dist - 4.0).abs() < 1e-3, "lado {i}: {dist}");
                }
            }
        }
    }
}

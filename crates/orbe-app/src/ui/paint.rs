//! Executa uma camada da lista de desenho numa janela GPUI.

use gpui::{
    App, Background, Bounds, BoxShadow, ContentMask, Corners, FontWeight, Hsla, PathBuilder,
    Pixels, Point, Radians, Rgba, SharedString, TextRun, TransformationMatrix, Window, fill,
    linear_color_stop, linear_gradient, point, px, quad, size, transparent_black,
};

use super::scripts::{self, MPLUS};
use super::{Align, Edge, Face, Fill, Layer, Op, Style, Text};
use crate::geom::Rect;
use crate::i18n::{self, Lang};
use crate::images;
use crate::tokens as tk;
use crate::vector;

/// Os tipos ja feitos, um por familia e peso.
fn face_font(family: &'static str, face: Face) -> gpui::Font {
    let mut f = gpui::font(family);
    f.weight = match face {
        Face::Extra => FontWeight::EXTRA_BOLD,
        Face::Bold => FontWeight::BOLD,
    };
    if family == MPLUS {
        static FALLBACKS: std::sync::LazyLock<gpui::FontFallbacks> =
            std::sync::LazyLock::new(|| {
                gpui::FontFallbacks::from_fonts(
                    [
                        scripts::JAPANESE_FALLBACK,
                        scripts::CHINESE,
                        scripts::KOREAN,
                    ]
                    .map(String::from)
                    .to_vec(),
                )
            });
        f.fallbacks = Some(FALLBACKS.clone());
    }
    f
}

fn shape(
    window: &Window,
    s: SharedString,
    size: Pixels,
    face: Face,
    family: &'static str,
) -> gpui::ShapedLine {
    let run = TextRun {
        len: s.len(),
        font: face_font(family, face),
        color: gpui::white(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window.text_system().shape_line(s, size, &[run], None)
}

/// Um pedaco de linha com o seu tipo de letra.
struct Part {
    line: gpui::ShapedLine,
    text: SharedString,
    x: Pixels,
    /// Espacamento entre letras.
    extra: Pixels,
}

/// Uma linha inteira: os pedacos, um a seguir ao outro, e a largura total.
struct Line {
    parts: Vec<Part>,
    width: Pixels,
}

fn line(window: &Window, s: &str, size: Pixels, face: Face, spacing: f32, lang: Lang) -> Line {
    let mut x = px(0.0);
    let mut last = px(0.0);
    let parts = scripts::segments(s, lang)
        .into_iter()
        .map(|(range, font)| {
            let text = SharedString::from(s[range].to_string());
            let line = shape(window, text.clone(), size, face, font.family);
            let extra = if font.cjk { px(0.0) } else { size * spacing };
            let part = Part {
                x,
                extra,
                text: text.clone(),
                line,
            };
            x += part.line.width + extra * text.chars().count() as f32;
            last = extra;
            part
        })
        .collect();
    // O espaco depois do ultimo caracter nao conta.
    Line {
        parts,
        width: x - last,
    }
}

/// Largura de um texto, nas mesmas unidades de `size`.
pub fn measure(window: &Window, s: &str, size: f32, face: Face, spacing: f32) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    // Mede a 100 px e escala: independente do tamanho da janela.
    let l = line(window, s, px(100.0), face, spacing, i18n::lang());
    let trailing = l.parts.last().map_or(px(0.0), |p| p.extra);
    f32::from(l.width + trailing) * size / 100.0
}

struct Cx {
    origin: Point<Pixels>,
    k: f32,
    dx: f32,
    dy: f32,
}

impl Cx {
    fn point(&self, x: f32, y: f32) -> Point<Pixels> {
        point(
            self.origin.x + px((x + self.dx) * self.k),
            self.origin.y + px((y + self.dy) * self.k),
        )
    }
    fn bounds(&self, r: Rect) -> Bounds<Pixels> {
        Bounds {
            origin: self.point(r.x, r.y),
            size: size(px(r.w * self.k), px(r.h * self.k)),
        }
    }
    fn len(&self, v: f32) -> Pixels {
        px(v * self.k)
    }
    fn corners(&self, r: [f32; 4]) -> Corners<Pixels> {
        Corners {
            top_left: self.len(r[0]),
            top_right: self.len(r[1]),
            bottom_right: self.len(r[2]),
            bottom_left: self.len(r[3]),
        }
    }
}

pub fn layer(layer: &Layer, origin: Point<Pixels>, k: f32, window: &mut Window, cx: &mut App) {
    let c = Cx {
        origin,
        k,
        dx: layer.dx,
        dy: layer.dy,
    };
    ops(&c, &layer.ops, 0, window, cx);
}

/// Executa ate ao `PopClip` correspondente; devolve o indice seguinte.
fn ops(c: &Cx, list: &[Op], mut i: usize, window: &mut Window, cx: &mut App) -> usize {
    while i < list.len() {
        match &list[i] {
            Op::PushClip(r) => {
                let mask = ContentMask {
                    bounds: c.bounds(*r),
                };
                i = window.with_content_mask(Some(mask), |window| ops(c, list, i + 1, window, cx));
                continue;
            }
            Op::PopClip => return i + 1,
            Op::Quad(r, style) => paint_quad(c, *r, style, window),
            Op::Text(t) => paint_text(c, t, window),
            Op::Image {
                key,
                r,
                radius,
                data,
                failed,
                name,
                ..
            } => {
                if let Some(data) = data {
                    let corners = c.corners([*radius; 4]);
                    // Um fundo pinta-se maior do que `r`, com a margem cortada.
                    let (b, mask) = if images::stretched(key) {
                        let size = data.size(0);
                        let (w, h) = (size.width.0 as u32, size.height.0 as u32);
                        let mask = ContentMask {
                            bounds: c.bounds(*r),
                        };
                        (c.bounds(images::gutter_bounds(*r, w, h)), Some(mask))
                    } else {
                        (c.bounds(*r), None)
                    };
                    let painted = window.with_content_mask(mask, |window| {
                        window.paint_image(b, b, corners, data.clone(), 0, false)
                    });
                    if let Err(e) = painted {
                        log::warn!("{e}");
                    }
                } else if *failed && let Some(name) = name {
                    let t = Text::new(name.clone(), r.inset(3.0), 13.0)
                        .color(super::white())
                        .center();
                    paint_text(c, &t, window);
                }
            }
            Op::Svg {
                name,
                r,
                color,
                angle,
            } => {
                let b = c.bounds(*r);
                let mut m = TransformationMatrix::unit();
                if *angle != 0.0 {
                    let centre = b.center().scale(window.scale_factor());
                    m = m
                        .translate(centre)
                        .rotate(Radians(*angle))
                        .translate(point(-centre.x, -centre.y));
                }
                let data = vector::svg(name);
                if let Err(e) = window.paint_svg(
                    b,
                    SharedString::from(*name),
                    Some(data.as_bytes()),
                    m,
                    (*color).into(),
                    cx,
                ) {
                    log::warn!("svg {name}: {e}");
                }
            }
            Op::Poly(pts, color) => path(c, pts, None, true, *color, window),
            Op::Stroke {
                pts,
                width,
                color,
                closed,
            } => path(c, pts, Some(*width), *closed, *color, window),
        }
        i += 1;
    }
    i
}

fn path(
    c: &Cx,
    pts: &[(f32, f32)],
    width: Option<f32>,
    closed: bool,
    color: Rgba,
    window: &mut Window,
) {
    if pts.len() < 2 {
        return;
    }
    let mut b = match width {
        Some(w) => PathBuilder::stroke(c.len(w)),
        None => PathBuilder::fill(),
    };
    b.move_to(c.point(pts[0].0, pts[0].1));
    for p in &pts[1..] {
        b.line_to(c.point(p.0, p.1));
    }
    if closed {
        b.close();
    }
    if let Ok(p) = b.build() {
        window.paint_path(p, color);
    }
}

fn paint_quad(c: &Cx, r: Rect, s: &Style, window: &mut Window) {
    let b = c.bounds(r);
    let corners = c.corners(s.radius);
    if !s.shadows.is_empty() {
        let shadows: Vec<BoxShadow> = s
            .shadows
            .iter()
            .map(|sh| BoxShadow {
                color: sh.color.into(),
                offset: point(px(0.0), c.len(sh.dy)),
                blur_radius: c.len(sh.blur),
                spread_radius: c.len(sh.spread),
                inset: false,
            })
            .collect();
        window.paint_drop_shadows(b, corners, &shadows);
    }
    match &s.fill {
        None => {}
        Some(Fill::Solid(color)) => {
            window.paint_quad(fill(b, *color).corner_radii(corners));
        }
        Some(Fill::V(stops)) => gradient(b, corners, stops, true, window),
        Some(Fill::H(stops)) => gradient(b, corners, stops, false, window),
    }
    if let Some((w, color)) = s.border {
        window.paint_quad(quad(
            b,
            corners,
            transparent_black(),
            c.len(w),
            color,
            Default::default(),
        ));
    }
}

/// GPUI so tem gradientes de duas cores: com mais paragens, pinta faixas recortadas.
fn gradient(
    b: Bounds<Pixels>,
    corners: Corners<Pixels>,
    stops: &[(f32, Rgba)],
    vertical: bool,
    window: &mut Window,
) {
    let angle = if vertical { 180.0 } else { 90.0 };
    let n = stops.len();
    let background = |i: usize| -> Background {
        let (a, z) = (stops[i], stops[(i + 1).min(n - 1)]);
        linear_gradient(
            angle,
            linear_color_stop(a.1, a.0),
            linear_color_stop(z.1, z.0),
        )
    };
    if n <= 2 {
        window.paint_quad(fill(b, background(0)).corner_radii(corners));
        return;
    }
    for i in 0..n - 1 {
        let from = if i == 0 { 0.0 } else { stops[i].0 };
        let to = if i == n - 2 { 1.0 } else { stops[i + 1].0 };
        let band = if vertical {
            Bounds {
                origin: point(b.origin.x, b.origin.y + b.size.height * from),
                size: size(b.size.width, b.size.height * (to - from)),
            }
        } else {
            Bounds {
                origin: point(b.origin.x + b.size.width * from, b.origin.y),
                size: size(b.size.width * (to - from), b.size.height),
            }
        };
        let paint = fill(b, background(i)).corner_radii(corners);
        window.with_content_mask(Some(ContentMask { bounds: band }), |window| {
            window.paint_quad(paint)
        });
    }
}

/// Ate onde a letra encolhe para caber antes de levar reticencias.
const SMALLEST: f32 = 0.78;

fn paint_text(c: &Cx, t: &Text, window: &mut Window) {
    if t.s.is_empty() {
        return;
    }
    let lang = t.lang.unwrap_or_else(i18n::lang);
    let mut size = c.len(t.size);
    let max = c.len(t.r.w);
    let slack = max + px(1.5);
    let mut built = line(window, &t.s, size, t.face, t.spacing, lang);
    if t.fit && built.width > slack {
        // Nunca abaixo do mais pequeno da escala.
        let floor = (f32::from(c.len(tk::TEXT_MIN)) / f32::from(size)).min(1.0);
        size *= (f32::from(max) / f32::from(built.width)).max(SMALLEST.max(floor));
        built = line(window, &t.s, size, t.face, t.spacing, lang);
    }
    // Reticencias quando nao cabe (com folga para arredondamentos).
    if built.width > slack {
        let all: Vec<char> = t.s.chars().collect();
        let mut n = all.len();
        while n > 0 {
            n -= 1;
            let cut: String = all[..n].iter().collect::<String>().trim_end().to_string() + "…";
            built = line(window, &cut, size, t.face, t.spacing, lang);
            if built.width <= max {
                break;
            }
        }
    }
    let at = c.point(t.r.x, t.r.y);
    let x = match t.align {
        Align::Left => at.x,
        Align::Center => at.x + (max - built.width) / 2.0,
        Align::Right => at.x + max - built.width,
    };
    // A linha de base vem sempre do M PLUS: as fontes do Windows assentam nela.
    let base = shape(window, "A".into(), size, t.face, MPLUS);
    let baseline = at.y + (c.len(t.r.h) - base.ascent - base.descent) / 2.0 + base.ascent;
    let origin = point(x, baseline);
    let mut all = |dx: Pixels, dy: Pixels, color: Rgba| {
        for part in &built.parts {
            let at = point(origin.x + part.x + dx, origin.y + dy);
            glyphs(part, size, at, color, window);
        }
    };
    match t.edge {
        Edge::None => {}
        Edge::Outline => {
            let soft = Rgba {
                a: 0.22,
                ..t.edge_color
            };
            for (dx, dy) in [(0.0, 2.6), (-1.0, 2.0), (1.0, 2.0)] {
                all(c.len(dx), c.len(dy), soft);
            }
            for (dx, dy) in [(0.0, 1.0), (1.0, 0.0), (-1.0, 0.0), (0.0, -1.0)] {
                all(c.len(dx), c.len(dy), t.edge_color);
            }
        }
        Edge::Drop(dy, color) => all(px(0.0), c.len(dy), color),
    }
    all(px(0.0), px(0.0), t.color);
}

fn glyphs(part: &Part, size: Pixels, origin: Point<Pixels>, color: Rgba, window: &mut Window) {
    let color: Hsla = color.into();
    for run in &part.line.runs {
        for g in run.glyphs.iter() {
            // Espacamento: um passo por caracter anterior.
            let before = part.text.get(..g.index).map_or(0, |p| p.chars().count());
            let p = point(
                origin.x + g.position.x + part.extra * before as f32,
                origin.y + g.position.y,
            );
            let result = if g.is_emoji {
                window.paint_emoji(p, run.font_id, g.id, size)
            } else {
                window.paint_glyph(p, run.font_id, g.id, size, color)
            };
            if let Err(e) = result {
                log::warn!("{e}");
            }
        }
    }
}

//! Pecas repetidas do mockup: botao de gel, janela, aba de borda, etc.

use super::Shape;
use super::{Edge, Face, Style, Text, Ui, rgb, rgba, white};
use crate::action::Action;
use crate::geom::{Rect, rect};
use crate::nav::Kind;
use crate::pad::Label;
use crate::settings::Tint;
use crate::slider::{KNOB, Range};
use crate::theme::Mix;
use crate::theme::Theme;
use crate::tokens as tk;

pub fn gel(t: &Theme) -> Style {
    Style::vertical(&[(0.0, t.button[0]), (0.52, t.button[1]), (1.0, t.button[2])])
}

/// Realce das linhas com o foco.
pub fn selection(t: &Theme) -> Style {
    Style::horizontal(&[(0.0, t.row[0]), (0.65, t.row[1]), (1.0, t.row[2])])
}

fn brighter(mut s: Style) -> Style {
    let lift = |c: &mut gpui::Rgba| {
        c.r = (c.r * 1.16).min(1.0);
        c.g = (c.g * 1.16).min(1.0);
        c.b = (c.b * 1.16).min(1.0);
    };
    match &mut s.fill {
        Some(super::Fill::V(stops) | super::Fill::H(stops)) => {
            stops.iter_mut().for_each(|p| lift(&mut p.1))
        }
        Some(super::Fill::Solid(c)) => lift(c),
        None => {}
    }
    s
}

/// A moldura, na cor do tema, do que esta escolhido (amostras, avatares, idiomas): o laranja
/// fica so para o foco.
pub fn select_ring(ui: &mut Ui, r: Rect, radius: f32) {
    let t = ui.theme;
    ui.quad(
        r.inset(-3.0),
        Style::default().radius(radius + 3.0).border(3.0, t.deep),
    );
    ui.quad(
        r.inset(-2.5),
        Style::default()
            .radius(radius + 2.5)
            .border(2.5, t.tab_sel[1]),
    );
}

#[allow(clippy::too_many_arguments)]
pub fn button(
    ui: &mut Ui,
    key: &str,
    r: Rect,
    label: &'static str,
    action: Action,
    desc: &str,
    disabled: bool,
) {
    let t = ui.theme;
    let focused = ui.focused(key);
    let radius = r.h / 2.0;
    let mut s = if disabled {
        Style::solid(t.disabled)
    } else {
        gel(&t)
    }
    .radius(radius)
    .border(
        tk::B_CONTROL,
        if disabled { t.card_edge } else { t.button_rim },
    );
    if focused && !disabled {
        s = brighter(s);
    }
    ui.quad(r, s);
    let size = if r.h < tk::BUTTON_H {
        tk::TEXT_S
    } else {
        tk::TEXT_M
    };
    let text = Text::new(label, r, size).center().fit();
    ui.text(if disabled {
        text.color(t.disabled_text)
    } else {
        text.color(t.button_text).drop(1.0, rgba(0x0c1838, 0.9))
    });
    ui.hit(key, Shape::pill(r).halo(), action, desc, Kind::Other);
    if let Some(h) = ui.last_hit() {
        h.disabled = disabled;
        h.label = Some(label);
    }
}

pub fn button_width(ui: &Ui, label: &str) -> f32 {
    (ui.measure(label, tk::TEXT_M, Face::Extra, 0.02) + 28.0).max(tk::BUTTON_MIN_W)
}

/// Bola de gel com um icone.
pub fn ball(
    ui: &mut Ui,
    key: &str,
    r: Rect,
    glyph: &'static str,
    pressed: bool,
    action: Action,
    desc: &str,
) {
    let t = ui.theme;
    let focused = ui.focused(key);
    let radius = r.w / 2.0;
    let (mut s, color) = if pressed {
        (
            Style::vertical(&[(0.0, t.tab_sel[0]), (1.0, t.tab_sel[2])]),
            t.tab_sel_text,
        )
    } else {
        (gel(&t), white())
    };
    s = s.radius(radius).border(tk::B_CONTROL, t.button_rim);
    if focused {
        s = brighter(s);
    }
    ui.quad(r, s);
    ui.svg(glyph, r.inset(r.w * 0.15), color);
    ui.hit(key, Shape::pill(r).halo(), action, desc, Kind::Other);
}

/// Botao redondo do canto superior direito.
pub fn icon_button(
    ui: &mut Ui,
    key: &str,
    r: Rect,
    glyph: &'static str,
    action: Action,
    desc: &str,
) {
    let t = ui.theme;
    let focused = ui.focused(key);
    let mut s = gel(&t).radius(r.w / 2.0).border(2.0, t.rim_light).shadow(
        2.0,
        4.0,
        1.0,
        rgba(0x000000, 0.4),
    );
    ui.quad(r.inset(-1.0), Style::solid(t.deep).radius(r.w / 2.0 + 1.0));
    if focused {
        s = brighter(brighter(s));
    }
    ui.quad(r, s);
    ui.svg(glyph, r.inset(2.0), white());
    let shape = Shape::pill(r.inset(-1.0)).halo();
    ui.hit(key, shape, action, desc, Kind::Other);
}

/// Janela de borda marinho (de aco, no escuro).
pub fn window(ui: &mut Ui, r: Rect) {
    let t = ui.theme;
    ui.quad(
        r,
        tk::shadow_window(Style::solid(t.window).radius(tk::R_WINDOW)),
    );
    edge(ui, r, [tk::R_WINDOW; 4], tk::B_WINDOW);
}

/// Borda de uma janela; no escuro, um fio de sombra por fora do aco.
pub fn edge(ui: &mut Ui, r: Rect, radius: [f32; 4], width: f32) {
    let t = ui.theme;
    let [a, b, c, d] = radius;
    ui.quad(
        r,
        Style::default()
            .corners(a, b, c, d)
            .border(if t.dark { width - 1.0 } else { width }, t.frame),
    );
    if t.dark {
        ui.quad(
            r.inset(-1.0),
            Style::default()
                .corners(a + 1.0, b + 1.0, c + 1.0, d + 1.0)
                .border(1.0, t.deep),
        );
    }
}

/// Area util de uma janela (dentro da borda e do enchimento).
pub fn inner(r: Rect) -> Rect {
    r.pad(tk::MARGIN, tk::MARGIN_TOP, tk::MARGIN, tk::MARGIN)
}

/// Barra de titulo escura, sempre a esquerda; devolve a sua altura mais a folga.
pub fn title(ui: &mut Ui, r: Rect, text: &str, right: Option<String>) -> f32 {
    let th = ui.theme;
    let bar = rect(r.x, r.y, r.w, tk::TITLE_H);
    ui.quad(bar, Style::solid(th.title).radius(tk::TITLE_H / 2.0));
    if th.dark {
        // No escuro, um filete claro em cima separa a barra da janela.
        ui.fill(
            rect(
                bar.x + tk::TITLE_INSET,
                bar.y + 1.0,
                bar.w - 2.0 * tk::TITLE_INSET,
                1.0,
            ),
            rgba(0xffffff, 0.2),
        );
    }
    let body = bar.pad(tk::TITLE_INSET, 0.0, tk::TITLE_INSET, 0.0);
    let taken = right.as_ref().map_or(0.0, |s| {
        ui.measure(s, tk::TEXT_M, Face::Extra, 0.02) + tk::GAP
    });
    let mut t = Text::new(text.to_string(), body, tk::TEXT_M)
        .color(th.title_text)
        .fit();
    t.r.w -= taken;
    ui.text(t);
    if let Some(right) = right {
        ui.text(
            Text::new(right, body, tk::TEXT_M)
                .color(th.title_text)
                .right(),
        );
    }
    tk::TITLE_H + tk::TITLE_GAP
}

/// Quanto uma peca encostada a borda da janela continua para fora dela: o maior
/// deslize de entrada ou saida de um ecra nao chega a descobrir a borda.
pub const BLEED: f32 = 32.0;

/// O corpo de uma aba: a de borda continua para fora da janela.
fn bleed(r: Rect, back: bool) -> Rect {
    if !back && r.x <= 0.0 {
        r.pad(-BLEED, 0.0, 0.0, 0.0)
    } else {
        r
    }
}

/// Aba de borda (launchers, seccoes, voltar).
pub struct Tab<'a> {
    pub key: &'a str,
    pub label: &'a str,
    pub action: Action,
    pub desc: &'a str,
    pub selected: bool,
    pub back: bool,
    pub login: bool,
}

pub fn tab(ui: &mut Ui, r: Rect, t: Tab) {
    let th = ui.theme;
    let focused = ui.focused(t.key);
    let big = t.login;
    let radius = if big { tk::R_WINDOW } else { tk::TAB_R };
    let (tl, bl) = if t.back { (radius, radius) } else { (0.0, 0.0) };
    let lit = t.selected;
    let (style, color) = if lit {
        (
            Style::horizontal(&[
                (0.0, th.tab_sel[0]),
                (0.55, th.tab_sel[1]),
                (1.0, th.tab_sel[2]),
            ])
            .shadow(0.0, 10.0, 2.0, th.tab_sel_glow),
            th.tab_sel_text,
        )
    } else if focused {
        (Style::solid(th.tab_focus), th.tab_focus_text)
    } else {
        (
            Style::horizontal(&[(0.0, th.tab[0]), (0.6, th.tab[1]), (1.0, th.tab[2])]).shadow(
                2.0,
                4.0,
                0.0,
                rgba(0x040a22, 0.35),
            ),
            white(),
        )
    };
    ui.quad(bleed(r, t.back), style.corners(tl, radius, radius, bl));
    if focused && !ui.keys {
        // Contorno por dentro, como no mockup.
        let inner = r.inset(2.0);
        ui.quad(
            inner,
            Style::default()
                .corners(
                    tl.max(1.0) - 1.0,
                    radius - 2.0,
                    radius - 2.0,
                    bl.max(1.0) - 1.0,
                )
                .border(2.0, th.tab_focus_text),
        );
    }
    let mut size = if big { tk::TEXT_L } else { tk::TEXT_M };
    let dot_x = r.right() - if big { 14.0 } else { 9.0 } - 9.0;
    // Um nome comprido numa aba estreita ("Ubisoft Connect") encolhe antes de cortar.
    let room = dot_x - 9.0 - r.x - 4.0;
    let wide = ui.measure(t.label, size, Face::Extra, 0.02);
    if wide > room {
        size = (size * room / wide).max(tk::TEXT_MIN);
    }
    ui.quad(
        rect(dot_x - 2.5, r.cy() - 6.5, 13.0, 13.0),
        Style::solid(th.dot_ring).radius(6.5),
    );
    ui.quad(
        rect(dot_x, r.cy() - 4.0, 8.0, 8.0),
        Style::solid(th.dot).radius(4.0),
    );
    let mut text = Text::new(
        t.label.to_string(),
        rect(r.x + 4.0, r.y, dot_x - 9.0 - r.x - 4.0, r.h),
        size,
    )
    .right()
    .color(color);
    if !lit && !focused {
        text.edge = Edge::Drop(1.0, th.deep);
    }
    ui.text(text);
    // As abas quase se tocam: o contorno fica rente.
    let shape = Shape::corners(r, [tl, radius, radius, bl]).reach(tk::TAB_STEP - tk::TAB_H);
    ui.hit(t.key, shape, t.action, t.desc, Kind::Tab);
    if let Some(h) = ui.last_hit() {
        h.selected = lit;
    }
}

/// Barra de rolagem ao lado direito de `view`.
pub fn scrollbar(ui: &mut Ui, view: Rect, offset: f32, content: f32) {
    if content <= view.h + 0.5 {
        return;
    }
    let t = ui.theme;
    // Dentro da borda direita do conteudo.
    let track = rect(view.right() - tk::SCROLL_W, view.y, tk::SCROLL_W, view.h);
    ui.quad(
        track,
        Style::solid(t.scroll_track)
            .radius(tk::SCROLL_W / 2.0)
            .border(tk::B_CONTROL, t.frame),
    );
    let h = (view.h * view.h / content).max(30.0);
    let y = view.y + (view.h - h) * (offset / (content - view.h)).clamp(0.0, 1.0);
    let thumb = rect(track.x + 3.0, y + 2.0, 10.0, h - 4.0);
    ui.quad(
        thumb,
        Style::horizontal(&[(0.0, t.thumb[0]), (0.55, t.thumb[1]), (1.0, t.thumb[2])]).radius(5.0),
    );
}

/* ---------- controles dos ajustes ---------- */

pub const TOGGLE_W: f32 = 36.0;

/// Calha com uma gema que acende quando ligado. Centrado em `cy`.
pub fn toggle(ui: &mut Ui, x: f32, cy: f32, on: bool) {
    let t = ui.theme;
    let tube = rect(x, cy - 9.0, TOGGLE_W, 18.0);
    ui.quad(
        tube,
        Style::solid(t.tube).radius(9.0).border(1.5, t.tube_rim),
    );
    let gem = rect(
        if on {
            tube.right() - 15.5
        } else {
            tube.x + 2.5
        },
        cy - 6.5,
        13.0,
        13.0,
    );
    let (mid, low) = if on {
        (t.accent, shade(t.accent, 0.72))
    } else {
        (t.gem_off, shade(t.gem_off, 0.72))
    };
    let mut s = Style::vertical(&[(0.0, mid), (1.0, low)]).radius(6.5);
    if on {
        s = s.shadow(0.0, 6.0, 1.0, gpui::Rgba { a: 0.7, ..t.accent });
    }
    ui.quad(gem, s);
    ui.quad(
        rect(gem.x + 3.0, gem.y + 2.0, 5.0, 3.5),
        Style::solid(rgba(0xffffff, if on { 0.9 } else { 0.45 })).radius(1.75),
    );
}

fn shade(c: gpui::Rgba, k: f32) -> gpui::Rgba {
    gpui::Rgba {
        r: c.r * k,
        g: c.g * k,
        b: c.b * k,
        a: c.a,
    }
}

/// Calha marinho, parte cheia palida e bola de gel.
pub fn slider(ui: &mut Ui, track: Rect, range: Range, value: u8) {
    let t = ui.theme;
    let knob = range.x_of(value, track);
    if let Some(mark) = range.mark {
        let x = range.x_of(mark, track);
        ui.quad(
            rect(x - 1.0, track.y - 4.5, 2.0, track.h + 9.0),
            Style::solid(t.tube_rim).radius(1.0),
        );
    }
    ui.quad(
        track,
        Style::solid(t.tube)
            .radius(track.h / 2.0)
            .border(1.5, t.tube_rim),
    );
    let fill = rect(
        track.x + 2.0,
        track.y + 2.0,
        (knob - track.x - 2.0).max(0.0),
        track.h - 4.0,
    );
    ui.quad(
        fill,
        Style::vertical(&[(0.0, t.accent), (1.0, shade(t.accent, 0.8))]).radius(fill.h / 2.0),
    );
    self::knob(ui, knob, track.cy());
}

/// A bola de um deslizante.
pub fn knob(ui: &mut Ui, cx: f32, cy: f32) {
    let t = ui.theme;
    let b = rect(cx - KNOB, cy - KNOB, 2.0 * KNOB, 2.0 * KNOB);
    ui.quad(
        b,
        gel(&t)
            .radius(KNOB)
            .border(1.8, t.button_rim)
            .shadow(1.5, 3.0, 0.0, rgba(0x040a22, 0.4)),
    );
    if t.dark {
        ui.quad(
            b.inset(-0.8),
            Style::default().radius(KNOB + 0.8).border(1.0, t.rim_light),
        );
    }
    ui.quad(
        rect(b.x + 4.5, b.y + 2.5, 9.0, 5.0),
        Style::vertical(&[(0.0, rgba(0xffffff, 0.65)), (1.0, rgba(0xffffff, 0.05))]).radius(2.5),
    );
}

/// Miniatura de um tema: fundo, janela e cor de destaque.
pub fn swatch(ui: &mut Ui, r: Rect, tint: Tint, selected: bool) {
    let now = ui.theme;
    let t = Theme::get(tint, now.dark);
    // No escuro os fundos quase se confundem: meio caminho ate ao claro.
    let bg = if now.dark {
        Mix::mix(t.bg, Theme::get(tint, false).bg, 0.7)
    } else {
        t.bg
    };
    ui.quad(
        r,
        Style::vertical(&[(0.0, bg[0]), (0.46, bg[1]), (0.70, bg[2]), (1.0, bg[3])]).radius(6.0),
    );
    let win = rect(r.x + 5.0, r.y + 9.0, r.w * 0.56, r.h - 15.0);
    ui.quad(win, Style::solid(t.window).radius(3.5).border(1.5, t.frame));
    ui.quad(
        rect(win.x + 2.5, win.y + 2.5, win.w - 5.0, 4.0),
        Style::solid(t.title).radius(2.0),
    );
    ui.quad(
        rect(win.x + 3.0, win.y + 9.0, win.w - 6.0, 4.0),
        Style::solid(t.header).radius(2.0),
    );
    // A aba escolhida e a cor de destaque.
    ui.quad(
        rect(
            win.right() + 3.0,
            r.y + 8.0,
            r.right() - win.right() - 7.0,
            5.0,
        ),
        Style::solid(t.tab_sel[1]).radius(2.5),
    );
    ui.quad(
        rect(
            win.right() + 3.0,
            r.y + 16.0,
            r.right() - win.right() - 7.0,
            5.0,
        ),
        Style::solid(t.accent).radius(2.5),
    );
    if selected {
        select_ring(ui, r, 6.0);
    } else {
        ui.quad(r, Style::default().radius(6.0).border(1.5, now.button_rim));
    }
}

/* ---------- botoes do controle e teclas ---------- */

const BALL: f32 = 19.0;

pub fn glyph_width(ui: &Ui, label: Label) -> f32 {
    match label {
        Label::Ball(..) => BALL,
        Label::Pill(t) => (ui.measure(t, tk::TEXT_XS, Face::Extra, 0.02) + 12.0).max(24.0),
    }
}

/// Um botao do controle em `x`, centrado em `cy`; devolve a largura.
pub fn glyph(ui: &mut Ui, label: Label, x: f32, cy: f32) -> f32 {
    let t = ui.theme;
    let w = glyph_width(ui, label);
    match label {
        Label::Ball(name, letter) => {
            let r = rect(x, cy - BALL / 2.0, BALL, BALL);
            ui.vector(name, r);
            if t.dark {
                ui.quad(
                    r.inset(-0.6),
                    Style::default()
                        .radius(BALL / 2.0 + 0.6)
                        .border(1.0, t.rim_light),
                );
            }
            if !letter.is_empty() {
                ui.text(
                    Text::new(letter, r, tk::TEXT_XS)
                        .center()
                        .color(white())
                        .drop(1.0, rgba(0x0c1838, 0.55)),
                );
            }
        }
        Label::Pill(text) => {
            let r = rect(x, cy - 8.0, w, 16.0);
            ui.quad(r, gel(&t).radius(8.0).border(1.5, t.button_rim));
            ui.text(
                Text::new(text, r, tk::TEXT_XS)
                    .center()
                    .color(white())
                    .drop(1.0, rgb(0x0c1838)),
            );
        }
    }
    w
}

/// O direcional, em cruz.
pub fn dpad(ui: &mut Ui, x: f32, cy: f32) {
    let r = rect(x, cy - BALL / 2.0, BALL, BALL);
    ui.vector("pad-dpad", r);
}

/// Tecla palida com o mesmo relevo; devolve a largura.
pub fn keycap(ui: &mut Ui, text: &str, x: f32, cy: f32) -> f32 {
    let t = ui.theme;
    let w = (ui.measure(text, tk::TEXT_XS, Face::Extra, 0.02) + 11.0).max(18.0);
    let r = rect(x, cy - 8.5, w, 16.0);
    ui.quad(
        r,
        Style::vertical(&[(0.0, t.key[0]), (1.0, t.key[1])])
            .radius(4.5)
            .border(1.0, t.key_rim)
            .shadow(1.6, 0.0, 0.0, t.key_rim),
    );
    ui.text(
        Text::new(text.to_string(), r, tk::TEXT_XS)
            .center()
            .color(t.key_text),
    );
    w
}

#[cfg(test)]
mod edge_tests {
    use super::*;
    use crate::geom::rect;

    #[test]
    fn a_tab_on_the_edge_still_covers_it_while_sliding() {
        let tab = bleed(rect(0.0, 62.0, 128.0, 23.0), false);
        // O deslize de um ecra e de 16 unidades, para um lado ou para o outro.
        assert!(tab.x + 16.0 < 0.0 && tab.right() == 128.0);
        assert_eq!(
            bleed(rect(18.0, 62.0, 110.0, 23.0), true),
            rect(18.0, 62.0, 110.0, 23.0)
        );
    }
}

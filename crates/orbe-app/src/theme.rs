//! Todas as cores da interface, por papel. Os dois modos partem do Aço (claro e
//! escuro); os outros temas rodam o tom e mantem a luminancia, por isso o
//! contraste do texto e o mesmo em todos. A cor do que esta escolhido e de cada
//! tema (`Look::chosen`), e com ela os interruptores, deslizantes e progresso.

use gpui::Rgba;

use crate::settings::{Mode, Tint};
use crate::tokens as tk;
use crate::ui::{rgb, rgba};

/// Uma cor, ou um grupo delas, a meio caminho entre dois temas.
pub trait Mix: Copy {
    fn mix(a: Self, b: Self, t: f32) -> Self;
    fn map(self, f: &dyn Fn(Rgba) -> Rgba) -> Self;
}

impl Mix for Rgba {
    fn mix(a: Self, b: Self, t: f32) -> Self {
        let m = |x: f32, y: f32| x + (y - x) * t;
        Rgba {
            r: m(a.r, b.r),
            g: m(a.g, b.g),
            b: m(a.b, b.b),
            a: m(a.a, b.a),
        }
    }
    fn map(self, f: &dyn Fn(Rgba) -> Rgba) -> Self {
        f(self)
    }
}

impl<const N: usize> Mix for [Rgba; N] {
    fn mix(a: Self, b: Self, t: f32) -> Self {
        std::array::from_fn(|i| Rgba::mix(a[i], b[i], t))
    }
    fn map(self, f: &dyn Fn(Rgba) -> Rgba) -> Self {
        self.map(f)
    }
}

macro_rules! roles {
    ($($(#[$doc:meta])* $name:ident: $ty:ty,)+) => {
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct Theme {
            pub dark: bool,
            /// Recoloracao dos fundos pre-renderizados (sombra, meio, luz).
            pub ramp: Option<[u32; 3]>,
            $($(#[$doc])* pub $name: $ty,)+
        }

        impl Theme {
            /// Passagem suave de um tema para outro.
            pub fn mix(a: Theme, b: Theme, t: f32) -> Theme {
                Theme {
                    dark: b.dark,
                    ramp: b.ramp,
                    $($name: Mix::mix(a.$name, b.$name, t),)+
                }
            }

            fn recolored(self, f: &dyn Fn(Rgba) -> Rgba) -> Theme {
                Theme {
                    dark: self.dark,
                    ramp: self.ramp,
                    $($name: Mix::map(self.$name, f),)+
                }
            }
        }
    };
}

roles! {
    /// Gradiente do fundo, de cima para baixo.
    bg: [Rgba; 4],
    scan: Rgba,
    mist: Rgba,
    login_base: Rgba,
    /// Veu sobre os fundos da entrada e da faixa (modo escuro).
    shade: Rgba,
    /// Borda das janelas e contornos.
    frame: Rgba,
    /// Contorno e sombra do texto branco.
    deep: Rgba,
    window: Rgba,
    card: Rgba,
    card_edge: Rgba,
    card_focus: Rgba,
    title: Rgba,
    title_text: Rgba,
    /// Cabecalhos de coluna e pilulas de grupo.
    header: Rgba,
    header_text: Rgba,
    text: Rgba,
    text2: Rgba,
    /// Realce da linha com o foco.
    row: [Rgba; 3],
    button: [Rgba; 3],
    button_rim: Rgba,
    button_text: Rgba,
    /// Aro claro dos botoes redondos do topo.
    rim_light: Rgba,
    tab: [Rgba; 3],
    tab_focus: Rgba,
    tab_focus_text: Rgba,
    tab_sel: [Rgba; 3],
    tab_sel_text: Rgba,
    tab_sel_glow: Rgba,
    dot_ring: Rgba,
    dot: Rgba,
    foot: Rgba,
    foot_login: Rgba,
    /// Faixa de avisos (metal).
    plate: [Rgba; 2],
    brush: Rgba,
    menu: Rgba,
    menu_edge: Rgba,
    /// Faixa por baixo do destaque.
    strip: [Rgba; 2],
    groove: Rgba,
    pick: Rgba,
    banner_frame: Rgba,
    rule: Rgba,
    wedge: Rgba,
    slate: Rgba,
    slate_focus: Rgba,
    disabled: Rgba,
    disabled_text: Rgba,
    /// Calha recuada de interruptores e controles deslizantes.
    tube: Rgba,
    tube_rim: Rgba,
    /// Parte cheia do deslizante e gema acesa.
    accent: Rgba,
    gem_off: Rgba,
    key: [Rgba; 2],
    key_rim: Rgba,
    key_text: Rgba,
    input: Rgba,
    veil: Rgba,
    veil_play: Rgba,
    band_veil: Rgba,
    progress: Rgba,
    scroll_track: Rgba,
    thumb: [Rgba; 3],
    placeholder: Rgba,
    sphere: Rgba,
    orb_tint: Rgba,
    /// Veladura sobre o fundo da entrada, nos temas sem recoloracao propria.
    wash: Rgba,
}

fn white() -> Rgba {
    rgb(0xffffff)
}

/// O Aço claro: as cores de sempre.
fn light() -> Theme {
    Theme {
        dark: false,
        ramp: None,
        bg: [rgb(0x3d5a8c), rgb(0x8a9fbd), rgb(0x5f7ba8), rgb(0x33507f)],
        scan: rgba(0x08143c, 0.11),
        mist: rgba(0xcddefa, 0.094),
        login_base: rgb(0x2a55c8),
        shade: rgba(0x040816, 0.0),
        frame: rgb(0x17316a),
        deep: rgb(0x0e1c44),
        window: rgb(0xdde0e4),
        card: rgb(0xf8f9fb),
        card_edge: rgb(0x8b97b0),
        card_focus: rgb(0xb7c8e4),
        title: rgb(0x2d3037),
        title_text: white(),
        header: rgb(0x4e6997),
        header_text: white(),
        text: rgb(0x161d31),
        text2: rgb(0x424a5e),
        row: [rgb(0x9fb5da), rgb(0xb7c8e4), rgba(0xb7c8e4, 0.35)],
        button: [rgb(0x647ab8), rgb(0x46599c), rgb(0x374984)],
        button_rim: rgb(0x13244f),
        button_text: white(),
        rim_light: rgb(0xcdd5e4),
        tab: [rgba(0x132c68, 0.82), rgb(0x22468c), rgb(0x2b549c)],
        tab_focus: rgb(0xd8f3ff),
        tab_focus_text: rgb(0x17316a),
        tab_sel: [rgb(0xeefcd9), rgb(0xd3fba6), rgb(0xb4e97c)],
        tab_sel_text: rgb(0x1d500c),
        tab_sel_glow: rgba(0xc4ff8c, 0.55),
        dot_ring: rgb(0xdbe7fa),
        dot: rgb(0x0e2458),
        foot: rgba(0x0e2052, 0.82),
        foot_login: rgba(0x0a2258, 0.86),
        plate: [rgb(0xe9ecf0), rgb(0xc2c9d6)],
        brush: rgba(0xffffff, 0.0),
        menu: rgb(0xdde0e4),
        menu_edge: rgb(0xf4f6f9),
        strip: [rgb(0xe2e6ec), rgb(0xb3bccb)],
        groove: rgb(0x8f9ab0),
        pick: rgb(0xd9f5ff),
        banner_frame: rgb(0xe8ebf1),
        rule: rgb(0x9aa6bd),
        wedge: rgb(0xb8c2d4),
        slate: rgb(0xa9b3c6),
        slate_focus: rgb(0xc3d2ec),
        disabled: rgb(0xb6bdcb),
        disabled_text: rgb(0x4a5266),
        tube: rgb(0x1c2c58),
        tube_rim: rgb(0x0e1a40),
        accent: rgb(0x9fe6ff),
        gem_off: rgb(0x8d99b8),
        key: [rgb(0xfbfcfe), rgb(0xd5dbe7)],
        key_rim: rgb(0x55648c),
        key_text: rgb(0x161d31),
        input: white(),
        veil: rgba(0x4a68a8, tk::VEIL_LIGHT),
        veil_play: rgba(0x0e1e46, tk::VEIL_PLAY_LIGHT),
        band_veil: rgba(0xa0c4f0, 0.42),
        progress: rgb(0xa8f5dc),
        scroll_track: rgb(0xaab6cc),
        thumb: [rgb(0x7b9bd4), rgb(0x3459a0), rgb(0x5c80c0)],
        placeholder: rgb(0x66738f),
        sphere: rgb(0xbed7ff),
        orb_tint: rgba(0x6e8cc4, 0.0),
        wash: rgba(0x000000, 0.0),
    }
}

/// O Aço escuro: ardosia funda, bordas de aco claro e titulos mais escuros.
fn dark() -> Theme {
    Theme {
        dark: true,
        ramp: None,
        bg: [rgb(0x16213d), rgb(0x2d3f64), rgb(0x1f2f52), rgb(0x111a33)],
        scan: rgba(0x02050f, 0.16),
        mist: rgba(0x9fb4e0, 0.06),
        login_base: rgb(0x14265c),
        shade: rgba(0x040816, 0.46),
        frame: rgb(0x7488b8),
        deep: rgb(0x080f26),
        window: rgb(0x2b364f),
        card: rgb(0x343f5a),
        card_edge: rgb(0x5a688c),
        card_focus: rgb(0x38508a),
        title: rgb(0x080c18),
        title_text: rgb(0xe4e9f5),
        header: rgb(0x3d5386),
        header_text: rgb(0xf0f3fb),
        text: rgb(0xe8ecf6),
        text2: rgb(0xaab4cc),
        row: [rgb(0x3a5390), rgb(0x34487c), rgba(0x34487c, 0.3)],
        button: [rgb(0x5d71ac), rgb(0x41538f), rgb(0x32427a)],
        button_rim: rgb(0x8495c2),
        button_text: white(),
        rim_light: rgb(0xa9b7d8),
        tab: [rgba(0x0b1a42, 0.85), rgb(0x172f62), rgb(0x22437e)],
        tab_focus: rgb(0xb4d6ec),
        tab_focus_text: rgb(0x0f2250),
        tab_sel: [rgb(0xe0f2c8), rgb(0xc2eb96), rgb(0xa2d46e)],
        tab_sel_text: rgb(0x17420a),
        tab_sel_glow: rgba(0xb4f07c, 0.32),
        dot_ring: rgb(0xbccbe8),
        dot: rgb(0x0b1c46),
        foot: rgba(0x081026, 0.86),
        foot_login: rgba(0x060d24, 0.88),
        plate: [rgb(0x3b445a), rgb(0x262e42)],
        brush: rgba(0xc8d4f0, 0.06),
        menu: rgb(0x262f44),
        menu_edge: rgb(0x66769e),
        strip: [rgb(0x3b445a), rgb(0x252d41)],
        groove: rgb(0x151b2b),
        pick: rgb(0xb4d6ec),
        banner_frame: rgb(0x55648a),
        rule: rgb(0x46547a),
        wedge: rgb(0x364263),
        slate: rgb(0x38435f),
        slate_focus: rgb(0x38508a),
        disabled: rgb(0x485169),
        disabled_text: rgb(0xaab2c6),
        tube: rgb(0x0b1122),
        tube_rim: rgb(0x6f80ae),
        accent: rgb(0x8fd8f4),
        gem_off: rgb(0x6c789a),
        key: [rgb(0x3f4a69), rgb(0x2c354e)],
        key_rim: rgb(0x8b9ac2),
        key_text: rgb(0xeef1f9),
        input: rgb(0x101729),
        veil: rgba(0x040814, tk::VEIL_DARK),
        veil_play: rgba(0x040814, tk::VEIL_PLAY_DARK),
        band_veil: rgba(0x050a1c, 0.55),
        progress: rgb(0x86dcc4),
        scroll_track: rgb(0x121a2e),
        thumb: [rgb(0x8aa4d8), rgb(0x5a78b8), rgb(0x7590c8)],
        placeholder: rgb(0x445072),
        sphere: rgb(0x9fbcf0),
        orb_tint: rgba(0x0a1430, 0.18),
        wash: rgba(0x000000, 0.0),
    }
}

/// O que um tema muda em relacao ao Aço.
struct Look {
    /// Tom dos botoes, abas, bordas e janelas (o do Aço e 220).
    hue: f32,
    /// Saturacao em relacao a do Aço.
    sat: f32,
    /// Luminancia das pecas escuras.
    deep: f32,
    /// Tom dos cabecalhos e do foco das abas.
    head: f32,
    /// Cor do que esta escolhido (o meio do gradiente da aba) e das pecas cheias;
    /// o Aço fica com o verde na aba e o azul nas pecas.
    chosen: u32,
    bg_light: [u32; 4],
    bg_dark: [u32; 4],
    ramp: Option<[u32; 3]>,
}

fn look(tint: Tint) -> Option<Look> {
    Some(match tint {
        Tint::Steel => return None,
        Tint::Mist => Look {
            hue: 215.0,
            sat: 0.6,
            deep: 1.05,
            head: 215.0,
            chosen: 0xd0c4ff,
            bg_light: [0x4c6690, 0xa4b2c6, 0x718aae, 0x425c85],
            bg_dark: [0x222c40, 0x3d4a63, 0x2d384f, 0x181f30],
            ramp: Some([0x2c3d68, 0x7a91b8, 0xe6eef8]),
        },
        Tint::Abyss => Look {
            hue: 225.0,
            sat: 1.12,
            deep: 0.72,
            head: 222.0,
            chosen: 0x7cecf0,
            bg_light: [0x22366a, 0x5d789f, 0x3c5788, 0x1b2d5a],
            bg_dark: [0x0a1129, 0x18284b, 0x121d3b, 0x070c1e],
            ramp: Some([0x040b2a, 0x183a74, 0x8cc0dc]),
        },
        Tint::Aurora => Look {
            hue: 229.0,
            sat: 1.12,
            deep: 1.0,
            head: 207.0,
            chosen: 0xf2b0ff,
            bg_light: [0x2440a8, 0x4f8ac6, 0x3a9cb4, 0x1c4488],
            bg_dark: [0x0e1954, 0x1b4474, 0x164e5c, 0x0a1a3e],
            ramp: None,
        },
        Tint::Lagoon => Look {
            hue: 190.0,
            sat: 0.78,
            deep: 1.0,
            head: 182.0,
            chosen: 0xffb9ab,
            bg_light: [0x2b6270, 0x84abb0, 0x4c858e, 0x22505e],
            bg_dark: [0x0e2a33, 0x1f4a52, 0x17383f, 0x091c24],
            ramp: Some([0x083444, 0x2a878c, 0xcaf0e6]),
        },
        Tint::Amethyst => Look {
            hue: 254.0,
            sat: 0.54,
            deep: 1.0,
            head: 262.0,
            chosen: 0xffec80,
            bg_light: [0x4c4a7a, 0x9894b2, 0x6a6792, 0x3e3c68],
            bg_dark: [0x1d1b33, 0x363254, 0x29263f, 0x141226],
            ramp: Some([0x1e1b46, 0x66619a, 0xded8ee]),
        },
        Tint::Graphite => Look {
            hue: 218.0,
            sat: 0.09,
            deep: 0.95,
            head: 218.0,
            chosen: 0x9cd8ff,
            bg_light: [0x555c67, 0xa6abb4, 0x777e89, 0x464c57],
            bg_dark: [0x181b20, 0x2d323b, 0x222630, 0x101216],
            ramp: Some([0x191c22, 0x666d79, 0xe4e8ee]),
        },
        Tint::Dusk => Look {
            hue: 232.0,
            sat: 0.56,
            deep: 0.95,
            head: 322.0,
            chosen: 0xffb0c4,
            bg_light: [0x525f86, 0xb09aa8, 0x877590, 0x414c74],
            bg_dark: [0x1a2038, 0x46384a, 0x2e2942, 0x131a2e],
            ramp: Some([0x252c56, 0x86698a, 0xf2d6d8]),
        },
    })
}

fn linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Luminancia relativa (WCAG) de uma cor opaca.
pub fn luminance(c: Rgba) -> f32 {
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}

fn to_hsl(c: Rgba) -> (f32, f32, f32) {
    let (max, min) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let l = (max + min) / 2.0;
    let d = max - min;
    if d <= f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs()).max(f32::EPSILON);
    let h = if max == c.r {
        ((c.g - c.b) / d).rem_euclid(6.0)
    } else if max == c.g {
        (c.b - c.r) / d + 2.0
    } else {
        (c.r - c.g) / d + 4.0
    };
    (h * 60.0, s.min(1.0), l)
}

fn from_hsl(h: f32, s: f32, l: f32, a: f32) -> Rgba {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let h = h.rem_euclid(360.0) / 60.0;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    Rgba {
        r: (r + m).clamp(0.0, 1.0),
        g: (g + m).clamp(0.0, 1.0),
        b: (b + m).clamp(0.0, 1.0),
        a,
    }
}

/// Novo tom e saturacao, com a luminancia pedida.
fn repaint(c: Rgba, hue: f32, sat: f32, factor: f32) -> Rgba {
    let (h, s, _) = to_hsl(c);
    if s < 0.02 {
        return c;
    }
    let y = luminance(c);
    let target = if y < 0.2 { y * factor } else { y };
    let h = hue + (h - 220.0) * 0.35;
    let s = (s * sat).min(1.0);
    at_luminance(h, s, target, c.a)
}

/// A cor com este tom e saturacao que tem a luminancia `y`.
fn at_luminance(h: f32, s: f32, y: f32, a: f32) -> Rgba {
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if luminance(from_hsl(h, s, mid, 1.0)) < y {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    from_hsl(h, s, (lo + hi) / 2.0, a)
}

impl Theme {
    pub fn get(tint: Tint, is_dark: bool) -> Theme {
        let base = if is_dark { dark() } else { light() };
        let Some(look) = look(tint) else { return base };
        let paint = |hue: f32| move |c: Rgba| repaint(c, hue, look.sat, look.deep);
        let mut t = base.recolored(&paint(look.hue));

        // Cabecalhos e foco das abas podem ter um segundo tom.
        let head = paint(look.head);
        t.header = head(base.header);
        t.tab_focus = head(base.tab_focus);
        t.wedge = head(base.wedge);
        t.pick = head(base.pick);

        // O escolhido tem cor propria; no escuro fica um pouco mais baixo.
        let chosen = rgb(look.chosen);
        let (h, s, _) = to_hsl(chosen);
        let y = luminance(chosen) * if is_dark { 0.85 } else { 1.0 };
        let middle = at_luminance(h, s, y, 1.0);
        t.tab_sel = [
            Rgba::mix(middle, white(), 0.6),
            middle,
            at_luminance(h, s, y * 0.76, 1.0),
        ];
        t.tab_sel_text = at_luminance(h, 0.7, 0.03, 1.0);
        t.tab_sel_glow = Rgba {
            a: if is_dark { 0.32 } else { 0.55 },
            ..middle
        };

        let stops = if is_dark { look.bg_dark } else { look.bg_light };
        t.bg = stops.map(rgb);
        t.ramp = look.ramp;
        t.accent = middle;
        t.progress = middle;
        t.login_base = t.bg[2];
        if tint == Tint::Aurora {
            t.wash = rgba(0x12c9a4, 0.17);
        }
        t
    }

    /// O tema escolhido nos ajustes, com o modo do Windows ja resolvido.
    pub fn resolve(tint: Tint, mode: Mode, system_dark: bool) -> Theme {
        Theme::get(tint, is_dark(mode, system_dark))
    }
}

pub fn is_dark(mode: Mode, system_dark: bool) -> bool {
    match mode {
        Mode::Light => false,
        Mode::Dark => true,
        Mode::Auto => system_dark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Os botoes do controle sao iguais em todos os temas (cores em `vector`).
    const PAD_A: u32 = 0x2e8049;
    const PAD_B: u32 = 0xb0414a;
    const PAD_X: u32 = 0x3562ad;
    const PAD_Y: u32 = 0x9a6c14;
    const PS_SLATE: u32 = 0x343d55;
    const PS_CROSS: u32 = 0x8cb8f4;
    const PS_CIRCLE: u32 = 0xf28c90;
    const PS_SQUARE: u32 = 0xe8a6d4;
    const PS_TRIANGLE: u32 = 0x82d8ac;

    #[test]
    fn pad_colours_are_the_ones_drawn() {
        let drawn = |name: &str, hex: u32| {
            assert!(
                crate::vector::svg(name).contains(&format!("#{hex:06x}")),
                "{name}"
            );
        };
        for (name, c) in [
            ("pad-a", PAD_A),
            ("pad-b", PAD_B),
            ("pad-x", PAD_X),
            ("pad-y", PAD_Y),
        ] {
            drawn(name, c);
        }
        for (name, c) in [
            ("pad-cross", PS_CROSS),
            ("pad-circle", PS_CIRCLE),
            ("pad-square", PS_SQUARE),
            ("pad-triangle", PS_TRIANGLE),
        ] {
            drawn(name, c);
            drawn(name, PS_SLATE);
        }
    }

    fn over(top: Rgba, under: Rgba) -> Rgba {
        let m = |a: f32, b: f32| a * top.a + b * (1.0 - top.a);
        Rgba {
            r: m(top.r, under.r),
            g: m(top.g, under.g),
            b: m(top.b, under.b),
            a: 1.0,
        }
    }

    fn ratio(a: Rgba, b: Rgba) -> f32 {
        let (x, y) = (luminance(a), luminance(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// (nome, frente, verdadeiro fundo, minimo)
    fn pairs(t: &Theme) -> Vec<(String, Rgba, Rgba, f32)> {
        let mut out: Vec<(String, Rgba, Rgba, f32)> = Vec::new();
        let mut add = |name: &str, fg: Rgba, bg: Rgba, min: f32| {
            out.push((name.to_string(), over(fg, bg), bg, min));
        };
        let w = t.window;
        add("texto/janela", t.text, w, 4.5);
        add("texto2/janela", t.text2, w, 4.5);
        for (i, stop) in t.row.iter().enumerate() {
            add(&format!("texto/realce{i}"), t.text, over(*stop, w), 4.5);
        }
        add("texto/cartao", t.text, t.card, 4.5);
        add("texto/cartao foco", t.text, t.card_focus, 4.5);
        add("titulo", t.title_text, t.title, 4.5);
        add("cabecalho", t.header_text, t.header, 4.5);
        // O texto do botao ocupa o meio do gradiente.
        let upper = Rgba::mix(t.button[0], t.button[1], 0.6);
        for (i, bg) in [upper, t.button[1], t.button[2]].into_iter().enumerate() {
            add(&format!("botao{i}"), t.button_text, bg, 4.5);
        }
        for (i, stop) in t.tab.iter().enumerate() {
            for under in t.bg {
                add(&format!("aba{i}"), white(), over(*stop, under), 4.5);
            }
        }
        add("aba foco", t.tab_focus_text, t.tab_focus, 4.5);
        for stop in t.tab_sel {
            add("aba escolhida", t.tab_sel_text, stop, 4.5);
        }
        for stop in t.plate {
            add("faixa de avisos", t.text, stop, 4.5);
        }
        add("menu", t.text, t.menu, 4.5);
        add("faixa recentes", t.text, t.slate, 4.5);
        add("faixa recentes foco", t.text, t.slate_focus, 4.5);
        add("cabecalho do submenu", t.text, t.wedge, 4.5);
        add("campo", t.text, t.input, 4.5);
        for stop in t.key {
            add("tecla", t.key_text, stop, 4.5);
        }
        add("rodape", white(), over(t.foot, t.bg[3]), 4.5);
        add(
            "rodape entrada",
            white(),
            over(t.foot_login, t.login_base),
            4.5,
        );
        add("texto contornado", white(), t.deep, 4.5);
        add("texto grande contornado", white(), t.deep, 3.0);
        // Contornos de controles e estados.
        add("borda da janela", t.frame, w, 3.0);
        add("aro do botao", t.button_rim, w, 3.0);
        add("aro da tecla", t.key_rim, w, 3.0);
        add("aro da calha", t.tube_rim, w, 3.0);
        add("cheio/calha", t.accent, t.tube, 3.0);
        add("gema apagada/calha", t.gem_off, t.tube, 3.0);
        add("desativado/janela", t.disabled, w, 1.3);
        add("texto desativado", t.disabled_text, t.disabled, 3.0);
        for c in [PAD_A, PAD_B, PAD_X, PAD_Y] {
            add("letra do controle", white(), rgb(c), 3.0);
        }
        for c in [PS_CROSS, PS_CIRCLE, PS_SQUARE, PS_TRIANGLE] {
            add("simbolo do controle", rgb(c), rgb(PS_SLATE), 3.0);
        }
        out
    }

    #[test]
    fn contrast_holds_in_every_theme_and_mode() {
        let mut failed = Vec::new();
        // (razao, nome) do par de texto normal mais fraco e do geral.
        let mut lowest_text = (f32::MAX, String::new());
        let mut lowest = (f32::MAX, String::new());
        for &tint in Tint::ALL {
            for is_dark in [false, true] {
                let t = Theme::get(tint, is_dark);
                for (name, fg, bg, min) in pairs(&t) {
                    let r = ratio(fg, bg);
                    let id = format!(
                        "{} {} {name}",
                        tint.id(),
                        if is_dark { "escuro" } else { "claro" }
                    );
                    if r < min {
                        failed.push(format!("{id}: {r:.2} < {min}"));
                    }
                    if min >= 4.5 && r < lowest_text.0 {
                        lowest_text = (r, id.clone());
                    }
                    if r / min < lowest.0 {
                        lowest = (r / min, format!("{id} {r:.2} (min {min})"));
                    }
                }
            }
        }
        println!(
            "texto normal mais fraco: {:.2} {}",
            lowest_text.0, lowest_text.1
        );
        println!("menor folga: {}", lowest.1);
        assert!(failed.is_empty(), "{}", failed.join("\n"));
    }

    #[test]
    fn steel_light_keeps_the_original_colours() {
        let t = Theme::get(Tint::Steel, false);
        assert_eq!(t.window, rgb(0xdde0e4));
        assert_eq!(t.frame, rgb(0x17316a));
        assert_eq!(t.header, rgb(0x4e6997));
        assert!(t.ramp.is_none());
    }

    #[test]
    fn steel_keeps_the_green_of_what_is_chosen() {
        let light = [0xeefcd9, 0xd3fba6, 0xb4e97c].map(rgb);
        let dark = [0xe0f2c8, 0xc2eb96, 0xa2d46e].map(rgb);
        assert_eq!(Theme::get(Tint::Steel, false).tab_sel, light);
        assert_eq!(Theme::get(Tint::Steel, true).tab_sel, dark);
    }

    /// Distancia em RGB, com os canais de 0 a 1.
    fn distance(a: Rgba, b: Rgba) -> f32 {
        ((a.r - b.r).powi(2) + (a.g - b.g).powi(2) + (a.b - b.b).powi(2)).sqrt()
    }

    #[test]
    fn each_theme_has_its_own_chosen_colour() {
        for is_dark in [false, true] {
            let chosen = |tint| Theme::get(tint, is_dark).tab_sel[1];
            for (i, &a) in Tint::ALL.iter().enumerate() {
                for &b in &Tint::ALL[i + 1..] {
                    let d = distance(chosen(a), chosen(b));
                    assert!(d >= 0.09, "{a:?} {b:?} {is_dark}: {d:.3}");
                }
                if a != Tint::Steel {
                    let hue = to_hsl(chosen(a)).0;
                    assert!(!(75.0..=160.0).contains(&hue), "{a:?} e verde: {hue:.0}");
                }
            }
        }
    }

    #[test]
    fn what_is_chosen_is_not_mistaken_for_the_focus() {
        for &tint in Tint::ALL {
            for is_dark in [false, true] {
                let t = Theme::get(tint, is_dark);
                let d = distance(t.tab_sel[1], rgb(0xffa42e));
                assert!(d >= 0.25, "{tint:?} {is_dark}: {d:.3}");
            }
        }
    }

    #[test]
    fn filled_parts_follow_the_chosen_colour_except_on_steel() {
        for &tint in Tint::ALL {
            for is_dark in [false, true] {
                let t = Theme::get(tint, is_dark);
                let (accent, progress) = match (tint, is_dark) {
                    (Tint::Steel, false) => (rgb(0x9fe6ff), rgb(0xa8f5dc)),
                    (Tint::Steel, true) => (rgb(0x8fd8f4), rgb(0x86dcc4)),
                    _ => (t.tab_sel[1], t.tab_sel[1]),
                };
                assert_eq!(
                    (t.accent, t.progress),
                    (accent, progress),
                    "{tint:?} {is_dark}"
                );
            }
        }
    }

    #[test]
    fn title_bars_and_fields_stand_out_from_the_window() {
        for &tint in Tint::ALL {
            for is_dark in [false, true] {
                let t = Theme::get(tint, is_dark);
                let bar = ratio(t.title, t.window);
                assert!(bar >= 1.4, "{tint:?} {is_dark} titulo {bar:.2}");
            }
            // No escuro o campo afunda-se; o veu claro nunca fica mais fraco.
            let t = Theme::get(tint, true);
            let field = ratio(t.input, t.window);
            assert!(field >= 1.2, "{tint:?} campo {field:.2}");
            assert!(Theme::get(tint, false).veil.a >= 0.5, "{tint:?}");
        }
    }

    #[test]
    fn dark_mode_is_a_slate_with_darker_titles_and_lighter_borders() {
        for &tint in Tint::ALL {
            let t = Theme::get(tint, true);
            assert!(luminance(t.title) < luminance(t.window), "{tint:?}");
            assert!(luminance(t.frame) > luminance(t.window), "{tint:?}");
            assert!(luminance(t.window) > 0.01, "nao e preto: {tint:?}");
            assert!(luminance(t.bg[1]) < luminance(Theme::get(tint, false).bg[1]));
        }
    }

    #[test]
    fn auto_mode_follows_windows() {
        assert!(!is_dark(Mode::Light, true));
        assert!(is_dark(Mode::Dark, false));
        assert!(is_dark(Mode::Auto, true));
        assert!(!is_dark(Mode::Auto, false));
        assert!(Theme::resolve(Tint::Lagoon, Mode::Auto, true).dark);
        assert!(!Theme::resolve(Tint::Lagoon, Mode::Auto, false).dark);
    }

    #[test]
    fn cross_fade_ends_on_the_target() {
        let a = Theme::get(Tint::Steel, false);
        let b = Theme::get(Tint::Dusk, true);
        let end = Theme::mix(a, b, 1.0);
        assert!((end.window.r - b.window.r).abs() < 1e-5);
        assert_eq!((end.dark, end.ramp), (b.dark, b.ramp));
        let half = Theme::mix(a, b, 0.5);
        assert!(luminance(half.window) < luminance(a.window));
        assert!(luminance(half.window) > luminance(b.window));
    }
}

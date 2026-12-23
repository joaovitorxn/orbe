//! Contas do reflow: a escala efetiva e onde cabe cada bloco numa area qualquer.
//! Tudo em unidades do palco; o desenho original e 853x480.

use crate::geom::{Rect, rect};
use crate::images::{SCREEN_H, SCREEN_W};
use crate::tokens as tk;

/// A menor area logica em que os ecras ainda se arrumam.
pub const MIN_W: f32 = 600.0;
pub const MIN_H: f32 = 340.0;

pub const TOP: f32 = 56.0;
pub const FOOT: f32 = 34.0;

/// Pixeis logicos por unidade, para uma janela de `vw`x`vh` e uma escala em %.
/// Uma escala que nao cabe e limitada aqui; o valor guardado nao muda.
pub fn unit_scale(vw: f32, vh: f32, percent: u8) -> f32 {
    let base = (vw / 853.0).min(vh / 480.0);
    let most = (vw / MIN_W).min(vh / MIN_H);
    (base * f32::from(percent) / 100.0).min(most).max(0.2)
}

/// Largura das abas coladas a esquerda.
pub fn side_width(w: f32) -> f32 {
    ((w - 853.0) / 2.0 + 190.0).clamp(144.0, 230.0)
}

/// A primeira aba de borda alinha com o topo da janela do conteudo.
pub fn tabs_top(w: f32, h: f32) -> f32 {
    content(w, h).y
}

/// A janela do conteudo: a mesma na Biblioteca, nos Launchers, na janela de um
/// launcher, na busca e nos Ajustes. Cresce com a area e encolhe com ela.
pub fn content(w: f32, h: f32) -> Rect {
    let left = side_width(w) + 20.0;
    let margin = (w - 853.0 + 73.0).clamp(12.0, 73.0);
    let room = w - left - margin;
    let width = room.min(860.0);
    let span = h - tk::CONTENT_TOP - FOOT - tk::CONTENT_BOTTOM;
    let tall = span.min(620.0);
    rect(
        left + (room - width) / 2.0,
        tk::CONTENT_TOP + ((span - tall) / 2.0).round(),
        width,
        tall,
    )
}

/// Quantas linhas inteiras de `row` cabem em `room` (nunca menos de uma).
pub fn rows_fit(room: f32, row: f32) -> usize {
    ((room + 0.01) / row).floor().max(1.0) as usize
}

/// Onde a rolagem de `total` linhas de `step` pode parar, com `shown` a vista.
pub fn row_stops(total: usize, shown: usize, step: f32) -> Vec<f32> {
    (0..=total.saturating_sub(shown))
        .map(|n| n as f32 * step)
        .collect()
}

/// A paragem mais perto de `at`.
pub fn nearest(stops: &[f32], at: f32) -> f32 {
    stops
        .iter()
        .copied()
        .min_by(|a, b| (a - at).abs().total_cmp(&(b - at).abs()))
        .unwrap_or(0.0)
}

/// A paragem para mostrar o que esta em `at`: a descer, a primeira daqui para a
/// frente; a subir, a ultima daqui para tras. Sem paragens, o proprio valor.
pub fn stop(stops: &[f32], at: f32, down: bool) -> f32 {
    let found = if down {
        stops.iter().find(|s| **s >= at - 0.5).or(stops.last())
    } else {
        stops
            .iter()
            .rev()
            .find(|s| **s <= at + 0.5)
            .or(stops.first())
    };
    found.copied().unwrap_or(at)
}

/// As pecas do Inicio.
#[derive(Debug, Clone, Copy)]
pub struct Home {
    pub plate: (f32, f32),
    pub sphere: (f32, f32, f32),
    /// O ecra do destaque; a faixa de botoes fica por baixo.
    pub hero: Rect,
    pub strip: f32,
    /// Ha lugar para "Ultima sessao".
    pub last_line: bool,
    pub banner: Rect,
}

/// `strip`: quanto da faixa dos avisos se ve (0 nada, 1 toda); sem ela as pecas
/// sobem e ganham o lugar.
pub fn home(w: f32, h: f32, strip: f32) -> Home {
    let top = 62.0 + 26.0 * strip;
    let room = h - FOOT - top;
    let x0 = (w - 853.0) / 2.0;
    let y0 = top + ((room - 354.0) / 2.0).max(0.0);
    let f = (room / 354.0).min(1.0);
    let banner_h = (96.0 * f * f).max(44.0);
    let banner_x = (x0 + 96.0).max(20.0);
    let banner = rect(
        banner_x,
        y0 + room.min(354.0) - 10.0 * f - banner_h,
        660.0f32
            .min(w - 2.0 * banner_x.min(96.0))
            .min(w - banner_x - 20.0),
        banner_h,
    );
    let hero_y = y0 + 9.0 * f;
    // Altura para o ecra: menos a faixa de botoes (35) e uma folga.
    let free = banner.y - hero_y - 35.0 - 2.0;
    let with_line = ((free - 23.0) / SCREEN_H).min(1.0);
    let last_line = with_line >= 0.7;
    let s = if last_line {
        with_line
    } else {
        ((free - 4.0) / SCREEN_H).min(1.0)
    };
    let hero_w = SCREEN_W * s;
    let right = (x0 + 740.0).min(w - 20.0);
    let hero = rect(right - hero_w, hero_y, hero_w, SCREEN_H * s);
    let plate = ((x0 + 96.0).max(24.0), y0 + 16.0 * f);
    let sx = (plate.0 + 190.0 + hero.x) / 2.0 - 3.0;
    Home {
        plate,
        sphere: (sx, y0 + 125.0 * f, 88.0 * s),
        hero,
        strip: (266.6 * s).max(204.0),
        last_line,
        banner,
    }
}

/// Uma janela centrada entre a barra de cima e a faixa de baixo, sem as tapar.
pub fn centered(area_w: f32, area_h: f32, w: f32, h: f32) -> Rect {
    let w = w.min(area_w - 24.0);
    let room = area_h - TOP - FOOT;
    let h = h.min(room - 4.0);
    rect((area_w - w) / 2.0, (TOP + (room - h) / 2.0).round(), w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_multiplies_the_unit_and_respects_the_minimum_area() {
        assert_eq!(unit_scale(1280.0, 720.0, 100), 1.5);
        assert!((unit_scale(1280.0, 720.0, 80) - 1.2).abs() < 1e-5);
        assert_eq!(unit_scale(1280.0, 720.0, 125), 1.875);
        // 150% nao cabe em 1280x720: fica no limite dos 340 de altura.
        assert!((unit_scale(1280.0, 720.0, 150) - 720.0 / 340.0).abs() < 1e-5);
        for (vw, vh) in [(640.0, 360.0), (1280.0, 720.0), (3440.0, 1440.0)] {
            for p in (80..=150).step_by(5) {
                let k = unit_scale(vw, vh, p);
                assert!(
                    vw / k >= MIN_W - 0.01 && vh / k >= MIN_H - 0.01,
                    "{vw}x{vh} {p}"
                );
            }
        }
        assert_eq!(unit_scale(0.0, 0.0, 150), 0.2);
    }

    #[test]
    fn original_measures_at_100_percent() {
        assert_eq!(side_width(853.0), 190.0);
        assert_eq!(content(853.0, 480.0), rect(210.0, 64.0, 570.0, 374.0));
        let h = home(853.0, 480.0, 1.0);
        assert_eq!(h.hero.w, SCREEN_W);
        assert_eq!(h.hero.x, 430.0);
        assert!(h.last_line);
    }

    #[test]
    fn blocks_stay_inside_every_area() {
        let areas = [
            (600.0, 340.0),
            (605.0, 340.0),
            (682.0, 384.0),
            (776.0, 436.0),
            (853.0, 480.0),
            (1066.0, 600.0),
            (853.0, 640.0),
            (1140.0, 480.0),
        ];
        for (w, h) in areas {
            let inside = |r: Rect, name: &str| {
                assert!(
                    r.x >= -0.01
                        && r.y >= TOP
                        && r.right() <= w + 0.01
                        && r.bottom() <= h - FOOT + 0.01,
                    "{name} {r:?} em {w}x{h}"
                );
            };
            let win = content(w, h);
            inside(win, "conteudo");
            assert!(win.x >= side_width(w) + 12.0 && win.right() <= w - 8.0);
            // Cinco abas de 27 mais o "Voltar" afastado.
            assert!(tabs_top(w, h) + 5.0 * 27.0 + 8.0 + 23.0 <= h - FOOT);

            let m = home(w, h, 1.0);
            let bare = home(w, h, 0.0);
            assert!(bare.plate.1 < m.plate.1 && bare.hero.y < m.hero.y);
            inside(bare.hero, "destaque sem avisos");
            assert!(bare.hero.bottom() <= bare.banner.y && bare.plate.1 >= 56.0 + 14.0);
            let plate = rect(m.plate.0, m.plate.1, 190.0, 140.0);
            let strip_end = m.hero.bottom() + 35.0 + if m.last_line { 23.0 } else { 0.0 };
            inside(plate, "menu");
            inside(m.banner, "faixa");
            inside(m.hero, "destaque");
            assert!(
                plate.right() <= m.hero.x,
                "menu sobre o destaque em {w}x{h}"
            );
            assert!(
                strip_end <= m.banner.y + 0.01,
                "destaque sobre a faixa {w}x{h}"
            );
            assert!(plate.bottom() <= m.banner.y, "menu sobre a faixa {w}x{h}");
            assert!(m.hero.cx() + m.strip / 2.0 <= w);
        }
    }

    #[test]
    fn windows_stay_between_the_bars() {
        let r = centered(600.0, 340.0, 660.0, 400.0);
        assert_eq!((r.x, r.w, r.h), (12.0, 576.0, 246.0));
        for h in [340.0, 384.0, 480.0, 640.0] {
            for tall in [128.0, 256.0, 281.0, 600.0] {
                let r = centered(853.0, h, 520.0, tall);
                assert!(r.y >= TOP && r.bottom() <= h - FOOT, "{h} {tall}");
            }
        }
    }

    #[test]
    fn lists_only_stop_on_whole_rows() {
        assert_eq!(rows_fit(217.0, 24.0), 9);
        assert_eq!(rows_fit(10.0, 24.0), 1);
        let stops = row_stops(12, 9, 24.0);
        assert_eq!(stops, [0.0, 24.0, 48.0, 72.0]);
        assert_eq!(nearest(&stops, 35.0), 24.0);
        assert_eq!(nearest(&stops, 500.0), 72.0);
        assert_eq!(stop(&stops, 25.0, true), 48.0);
        assert_eq!(stop(&stops, 47.0, false), 24.0);
        assert_eq!(stop(&[], 47.0, false), 47.0);
        assert_eq!(row_stops(3, 9, 24.0), [0.0]);
    }
}

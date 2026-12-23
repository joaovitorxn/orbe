//! Contas dos controles deslizantes: valor, posicao na calha, passos e aceleracao.

use std::time::{Duration, Instant};

use crate::geom::Rect;

/// Raio da bola: o centro nunca passa a menos disto das pontas da calha.
pub const KNOB: f32 = 9.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub min: u8,
    pub max: u8,
    pub step: u8,
    /// Marca suave na calha (o valor de fabrica da escala).
    pub mark: Option<u8>,
}

pub const SCALE: Range = Range {
    min: 80,
    max: 150,
    step: 5,
    mark: Some(100),
};
pub const VOLUME: Range = Range {
    min: 0,
    max: 100,
    step: 5,
    mark: None,
};
/// Sensibilidade do analogico.
pub const STICK: Range = Range {
    min: 20,
    max: 80,
    step: 5,
    mark: None,
};

impl Range {
    pub fn fraction(&self, value: u8) -> f32 {
        let v = value.clamp(self.min, self.max);
        f32::from(v - self.min) / f32::from(self.max - self.min)
    }

    /// Centro da bola para um valor, numa calha.
    pub fn x_of(&self, value: u8, track: Rect) -> f32 {
        track.x + KNOB + (track.w - 2.0 * KNOB) * self.fraction(value)
    }

    /// Valor (num passo certo) para uma posicao do rato.
    pub fn at(&self, x: f32, track: Rect) -> u8 {
        let t = ((x - track.x - KNOB) / (track.w - 2.0 * KNOB).max(1.0)).clamp(0.0, 1.0);
        let steps = f32::from((self.max - self.min) / self.step);
        self.min + (t * steps).round() as u8 * self.step
    }

    /// Centro da bola numa calha de pe: o maximo em cima.
    pub fn y_of(&self, value: u8, track: Rect) -> f32 {
        track.bottom() - KNOB - (track.h - 2.0 * KNOB) * self.fraction(value)
    }

    /// Valor para uma posicao do rato numa calha de pe.
    pub fn at_vertical(&self, y: f32, track: Rect) -> u8 {
        let lying = crate::geom::rect(0.0, 0.0, track.h, track.w);
        self.at(track.bottom() - y, lying)
    }

    /// Anda `steps` passos; um valor entre passos vai primeiro para o seguinte.
    pub fn nudge(&self, value: u8, steps: i32) -> u8 {
        let step = i32::from(self.step);
        let min = i32::from(self.min);
        let from = i32::from(value) - min;
        let base = if steps > 0 {
            from.div_euclid(step)
        } else {
            (from + step - 1).div_euclid(step)
        };
        let next = min + (base + steps) * step;
        next.clamp(min, i32::from(self.max)) as u8
    }
}

/// Mantida a direcao, os passos passam a valer mais.
#[derive(Default)]
pub struct Accel {
    last: Option<(u32, i8, Instant)>,
    run: u32,
}

/// Intervalo maximo entre repeticoes (o controle mais lento repete a cada 190 ms).
const HELD: Duration = Duration::from_millis(230);

impl Accel {
    /// Quantos passos vale este toque no controle `id`, na direcao `d`.
    pub fn press(&mut self, id: u32, d: i8, now: Instant) -> i32 {
        let same = self
            .last
            .is_some_and(|(i, dir, at)| i == id && dir == d && now.duration_since(at) < HELD);
        self.run = if same { self.run + 1 } else { 0 };
        self.last = Some((id, d, now));
        match self.run {
            0..6 => 1,
            _ => 2,
        }
    }
}

/// Um deslizante preso ao rato.
#[derive(Clone, Copy, Debug)]
pub struct Grab {
    pub track: Rect,
    pub range: Range,
    pub value: u8,
}

impl Grab {
    /// Leva o botao a `x`; diz se o valor mudou.
    pub fn to(&mut self, x: f32) -> bool {
        let value = self.range.at(x, self.track);
        let changed = value != self.value;
        self.value = value;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::rect;

    #[test]
    fn positions_and_values_agree() {
        let track = rect(100.0, 0.0, 200.0 + 2.0 * KNOB, 10.0);
        for range in [SCALE, VOLUME, STICK] {
            let mut v = range.min;
            while v <= range.max {
                assert_eq!(range.at(range.x_of(v, track), track), v);
                v += range.step;
            }
        }
        assert_eq!(VOLUME.at(0.0, track), 0);
        assert_eq!(VOLUME.at(9999.0, track), 100);
        assert_eq!(SCALE.at(SCALE.x_of(100, track) + 3.0, track), 100);
        assert_eq!(VOLUME.at(100.0 + KNOB + 100.0, track), 50);
        assert_eq!(SCALE.fraction(115), 0.5);
    }

    #[test]
    fn a_standing_track_has_the_maximum_on_top() {
        let track = rect(10.0, 100.0, 10.0, 86.0);
        for v in (0..=100).step_by(5) {
            assert_eq!(VOLUME.at_vertical(VOLUME.y_of(v, track), track), v);
        }
        assert_eq!(VOLUME.at_vertical(0.0, track), 100);
        assert_eq!(VOLUME.at_vertical(999.0, track), 0);
        assert!(VOLUME.y_of(100, track) < VOLUME.y_of(0, track));
    }

    #[test]
    fn steps_stay_on_the_grid_and_inside_the_range() {
        assert_eq!(VOLUME.nudge(60, 1), 65);
        assert_eq!(VOLUME.nudge(63, 1), 65);
        assert_eq!(VOLUME.nudge(63, -1), 60);
        assert_eq!(VOLUME.nudge(100, 1), 100);
        assert_eq!(VOLUME.nudge(0, -2), 0);
        assert_eq!(SCALE.nudge(80, -1), 80);
        assert_eq!(SCALE.nudge(100, 2), 110);
        assert_eq!(SCALE.nudge(150, 1), 150);
        assert_eq!(STICK.nudge(45, -1), 40);
    }

    #[test]
    fn holding_accelerates_and_releasing_resets() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let mut a = Accel::default();
        let held: Vec<i32> = (0..9).map(|i| a.press(1, 1, ms(i * 130))).collect();
        assert_eq!(held, [1, 1, 1, 1, 1, 1, 2, 2, 2]);
        assert_eq!(a.press(1, 1, ms(5000)), 1);
        for i in 0..8 {
            a.press(1, 1, ms(5000 + i * 100));
        }
        assert_eq!(a.press(1, -1, ms(5900)), 1);
        assert_eq!(a.press(2, -1, ms(5950)), 1);
    }

    #[test]
    fn dragging_follows_the_pointer_and_stops_at_the_ends() {
        let mut g = Grab {
            track: crate::geom::rect(100.0, 0.0, 200.0, 10.0),
            range: SCALE,
            value: 100,
        };
        assert!(g.to(100.0 + 200.0));
        assert_eq!(g.value, 150);
        assert!(!g.to(9000.0));
        assert!(g.to(-50.0));
        assert_eq!(g.value, 80);
        assert!(g.to(g.range.x_of(125, g.track) + 1.0));
        assert_eq!(g.value, 125);
    }
}

//! Animacoes da configuracao inicial: o que esta a correr e as contas dos tempos.
//! Sem desenho. Com as animacoes desligadas nada disto chega a comecar.

use std::time::Instant;

use crate::geom::{Rect, rect};
use crate::settings::Avatar;
use crate::ui::Layer;

/// A abertura, antes do primeiro passo.
pub const OPENING: f32 = 1.4;
/// Quando a janela comeca a abrir (para o som).
pub const OPEN_SOUND: f32 = 1.1;
/// A janela muda de um passo para o outro.
pub const TURN: f32 = 0.32;
/// O fim: a janela dobra-se na esfera e esta abre-se.
pub const FINISH: f32 = 0.9;
/// A contagem dos jogos de um launcher.
pub const COUNT: f32 = 0.5;
/// Entre duas linhas da lista depois da procura.
pub const LIST_GAP: f32 = 0.07;
/// Os icones achados ficam um instante a vista antes de a faixa fechar.
pub const HOLD: f32 = 0.4;
/// O avatar grande vira-se.
pub const FLIP: f32 = 0.24;
/// O ressalto do que se escolheu.
pub const BOUNCE: f32 = 0.22;
/// O aro que se abre do campo do nome.
pub const PULSE: f32 = 0.28;
/// Um dente dos aneis do fundo, em radianos.
pub const NOTCH: f32 = std::f32::consts::TAU / 16.0;

/// Um tempo que ja passou ha muito: tudo no sitio.
pub const DONE: f32 = 99.0;

/// 0..1 do tempo `t` entre `from` e `from + len`.
pub fn span(t: f32, from: f32, len: f32) -> f32 {
    ((t - from) / len).clamp(0.0, 1.0)
}

pub fn ease_out(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

pub fn ease_in_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Passa um pouco do fim e volta.
pub fn pop(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let x = x.clamp(0.0, 1.0);
    if x >= 1.0 {
        return 1.0;
    }
    let u = x - 1.0;
    1.0 + 2.9 * u * u * u + 1.9 * u * u
}

/// Sobe e desce uma vez: 0 nas pontas.
pub fn hump(t: f32, len: f32) -> f32 {
    if !(0.0..len).contains(&t) {
        return 0.0;
    }
    (t / len * std::f32::consts::PI).sin()
}

/// Quantos jogos mostrar `t` segundos depois de a linha aparecer.
pub fn count_up(t: f32, n: usize) -> usize {
    if t >= COUNT {
        return n;
    }
    ((n as f32 * ease_out(t / COUNT)) as usize).min(n)
}

pub fn lerp(a: f32, b: f32, p: f32) -> f32 {
    a + (b - a) * p
}

pub fn lerp_rect(a: Rect, b: Rect, p: f32) -> Rect {
    rect(
        lerp(a.x, b.x, p),
        lerp(a.y, b.y, p),
        lerp(a.w, b.w, p),
        lerp(a.h, b.h, p),
    )
}

/// A janela a abrir: primeiro um fio que se alarga (`wide`), depois a altura.
pub fn grow(target: Rect, wide: f32, tall: f32) -> Rect {
    let w = target.w * wide.clamp(0.0, 1.0);
    let h = if wide <= 0.0 {
        0.0
    } else {
        lerp(3.0, target.h, tall.clamp(0.0, 1.0))
    };
    rect(target.cx() - w / 2.0, target.cy() - h / 2.0, w, h)
}

/// Opacidade e deslocamento de uma linha que entra num passo novo.
pub fn row(t: f32, i: usize, dir: f32, gap: f32) -> (f32, f32) {
    let e = ease_out(span(t, 0.08 + i.min(8) as f32 * gap, 0.2));
    (e, dir * 26.0 * (1.0 - e))
}

/// Opacidade e deslocamento do que sai.
pub fn leaving(t: f32, dir: f32) -> (f32, f32) {
    let x = span(t, 0.0, 0.1);
    (1.0 - x, -dir * 26.0 * x * x)
}

pub struct Turn {
    pub at: Instant,
    /// 1 para a frente, -1 para tras.
    pub dir: f32,
    /// A janela e o ponto de onde se vem.
    pub from: Rect,
    pub dot: usize,
    /// O conteudo que sai.
    pub ghost: Vec<Layer>,
}

pub struct Finish {
    pub at: Instant,
    pub from: Rect,
    pub ghost: Vec<Layer>,
}

#[derive(Default)]
pub struct Intro {
    /// A abertura comeca no primeiro quadro, nao antes.
    pub pending: bool,
    /// Ja se desenhou o quadro escuro de partida.
    pub shown: bool,
    pub opening: Option<Instant>,
    /// O som de abrir a janela ja tocou.
    pub sounded: bool,
    pub turn: Option<Turn>,
    pub finish: Option<Finish>,
    /// A lista de launchers acabada de chegar da procura.
    pub listed: Option<Instant>,
    pub pulse: Option<Instant>,
    /// O avatar que estava antes, enquanto o grande se vira.
    pub flip: Option<(Avatar, Instant)>,
    pub bounce: Option<Instant>,
    /// Dentes rodados pelos aneis (antes, agora, quando).
    rings: (f32, f32, Option<Instant>),
    /// Do ultimo quadro: a janela do passo (no sitio final), o seu conteudo e o campo.
    pub win: Rect,
    pub content: Vec<Layer>,
    pub field: Rect,
    /// Entrou-se pela configuracao: a passagem para o Inicio dissolve o fundo.
    pub entering: bool,
    pub backdrop: Vec<Layer>,
    pub cover: Option<(Vec<Layer>, Instant)>,
}

fn secs(at: Option<Instant>) -> f32 {
    at.map_or(DONE, |t| t.elapsed().as_secs_f32())
}

/// As camadas no sitio e opacas, para as levar numa passagem.
pub fn still(mut layers: Vec<Layer>) -> Vec<Layer> {
    for l in &mut layers {
        (l.opacity, l.dx, l.dy) = (1.0, 0.0, 0.0);
    }
    layers
}

impl Intro {
    pub fn opening_t(&self) -> f32 {
        if self.pending {
            0.0
        } else {
            secs(self.opening)
        }
    }

    pub fn turn_t(&self) -> f32 {
        secs(self.turn.as_ref().map(|t| t.at))
    }

    pub fn listed_t(&self) -> f32 {
        secs(self.listed)
    }

    /// A janela ou o conteudo ainda nao estao no sitio.
    pub fn moving(&self) -> bool {
        self.pending || self.opening_t() < OPENING || self.turn_t() < TURN || self.finish.is_some()
    }

    /// Ainda ha quadros a pedir.
    pub fn busy(&self) -> bool {
        self.pending
            || self.opening.is_some()
            || self.turn.is_some()
            || self.finish.is_some()
            || self.listed.is_some()
            || self.pulse.is_some()
            || self.flip.is_some()
            || self.bounce.is_some()
            || self.cover.is_some()
            || self.rings.2.is_some()
    }

    /// Larga o que ja acabou (o fim e de quem faz a entrega).
    pub fn prune(&mut self) {
        let over = |at: Option<Instant>, len: f32| at.is_some() && secs(at) >= len;
        if over(self.opening, OPENING) {
            self.opening = None;
        }
        if over(self.turn.as_ref().map(|t| t.at), 0.7) {
            self.turn = None;
        }
        if over(self.listed, COUNT + 6.0 * LIST_GAP) {
            self.listed = None;
        }
        if over(self.pulse, PULSE) {
            self.pulse = None;
        }
        if over(self.flip.map(|f| f.1), FLIP) {
            self.flip = None;
        }
        if over(self.bounce, BOUNCE) {
            self.bounce = None;
        }
        if over(self.cover.as_ref().map(|c| c.1), 0.35) {
            self.cover = None;
        }
        if over(self.rings.2, TURN) {
            self.rings.2 = None;
        }
    }

    /// Uma entrada: tudo salta para o fim. Devolve `true` se o fim estava a correr.
    pub fn settle(&mut self) -> bool {
        self.pending = false;
        self.opening = None;
        self.turn = None;
        self.listed = None;
        self.pulse = None;
        self.flip = None;
        self.bounce = None;
        self.cover = None;
        self.rings.2 = None;
        self.finish.is_some()
    }

    pub fn open(&mut self, motion: bool) {
        self.settle();
        self.finish = None;
        self.pending = motion;
        self.shown = false;
        self.sounded = false;
        self.win = Rect::default();
        self.content.clear();
    }

    /// A passar de passo: leva a janela e o conteudo que se viam.
    pub fn turn(&mut self, motion: bool, dir: f32, dot: usize) {
        self.turn_rings(motion, dir);
        self.turn = motion.then(|| Turn {
            at: Instant::now(),
            dir,
            from: self.win,
            dot,
            ghost: still(std::mem::take(&mut self.content)),
        });
    }

    pub fn turn_rings(&mut self, motion: bool, dir: f32) {
        let now = self.ring_turn();
        self.rings = (now, self.rings.1 + dir, motion.then(Instant::now));
    }

    /// Quanto os aneis rodaram, em dentes.
    pub fn ring_turn(&self) -> f32 {
        let (from, to, at) = self.rings;
        lerp(from, to, ease_in_out(secs(at) / TURN))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_running() -> Intro {
        let mut i = Intro {
            win: rect(10.0, 10.0, 100.0, 80.0),
            ..Intro::default()
        };
        i.open(true);
        i.turn(true, 1.0, 0);
        i.listed = Some(Instant::now());
        i.pulse = Some(Instant::now());
        i.flip = Some((Avatar::default(), Instant::now()));
        i.bounce = Some(Instant::now());
        i
    }

    #[test]
    fn any_input_finishes_every_animation_at_once() {
        let mut i = all_running();
        assert!(i.moving() && i.busy());
        assert!(!i.settle());
        assert!(!i.moving() && !i.busy());
        assert_eq!(
            (i.opening_t(), i.turn_t(), i.listed_t()),
            (DONE, DONE, DONE)
        );
        assert_eq!(i.ring_turn(), 1.0);
        // No fim, quem chama fica a saber que tem de entregar.
        i.finish = Some(Finish {
            at: Instant::now(),
            from: i.win,
            ghost: Vec::new(),
        });
        assert!(i.settle());
    }

    #[test]
    fn without_motion_nothing_starts() {
        let mut i = Intro::default();
        i.open(false);
        i.turn(false, 1.0, 0);
        i.turn(false, -1.0, 1);
        assert!(!i.moving() && !i.busy());
        assert_eq!((i.opening_t(), i.turn_t()), (DONE, DONE));
        assert_eq!(i.ring_turn(), 0.0);
    }

    #[test]
    fn the_count_ends_on_the_exact_value() {
        for n in [0, 1, 7, 19, 1234] {
            let mut last = 0;
            for k in 0..=60 {
                let v = count_up(COUNT * k as f32 / 60.0, n);
                assert!(v >= last && v <= n, "{n}: {v}");
                last = v;
            }
            assert_eq!(count_up(COUNT, n), n);
            assert_eq!(count_up(DONE, n), n);
            assert_eq!(count_up(-0.2, n), 0);
        }
    }

    #[test]
    fn curves_start_and_end_in_place() {
        let target = rect(100.0, 50.0, 300.0, 200.0);
        assert_eq!(grow(target, 1.0, 1.0), target);
        assert_eq!(grow(target, 0.0, 0.0).h, 0.0);
        assert_eq!(grow(target, 1.0, 0.0).h, 3.0);
        assert_eq!(row(DONE, 5, 1.0, 0.025), (1.0, 0.0));
        assert_eq!(leaving(0.0, 1.0), (1.0, -0.0));
        assert_eq!(leaving(TURN, 1.0).0, 0.0);
        assert!(pop(0.0).abs() < 1e-5);
        assert_eq!(pop(1.0), 1.0);
        assert!((0..20).any(|k| pop(k as f32 / 20.0) > 1.0));
    }
}

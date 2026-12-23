//! Quem esta a mandar: o rato, o comando ou o teclado. Muda sozinho com a ultima
//! entrada verdadeira.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Cursor proprio do Windows; nada em cima das selecoes.
    Mouse,
    /// Marca ao lado do item com o foco; sem cursor.
    Pad,
    /// So o realce do foco.
    Keyboard,
}

/// Quanto o rato tem de andar (pixeis do ecra) para voltar a mandar.
const THRESHOLD: i32 = 3;

/// O que um movimento do rato valeu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    /// Movimento sintetico ou tremura: nada muda.
    Ignore,
    Move,
    /// O rato passou a mandar.
    Switch,
}

/// As posicoes sao do ecra, nao da janela: assim uma janela que muda de tamanho ou de
/// sitio debaixo de um rato parado nao conta como movimento.
#[derive(Debug, Clone, Copy)]
pub struct Input {
    pub mode: Mode,
    anchor: Option<(i32, i32)>,
}

impl Input {
    pub fn new(mode: Mode, at: Option<(i32, i32)>) -> Input {
        Input { mode, anchor: at }
    }

    pub fn moved(&mut self, at: (i32, i32)) -> Moved {
        let Some((x, y)) = self.anchor else {
            // Sem referencia, a primeira posicao so serve de referencia.
            self.anchor = Some(at);
            return if self.mode == Mode::Mouse {
                Moved::Move
            } else {
                Moved::Ignore
            };
        };
        let (dx, dy) = (at.0 - x, at.1 - y);
        if self.mode == Mode::Mouse {
            if dx == 0 && dy == 0 {
                return Moved::Ignore;
            }
            self.anchor = Some(at);
            Moved::Move
        } else if dx * dx + dy * dy >= THRESHOLD * THRESHOLD {
            self.mode = Mode::Mouse;
            self.anchor = Some(at);
            Moved::Switch
        } else {
            Moved::Ignore
        }
    }

    /// Outra entrada verdadeira (tecla, comando, botao do rato). `at` e onde o rato
    /// esta agora. Devolve `true` se o modo mudou.
    pub fn used(&mut self, mode: Mode, at: Option<(i32, i32)>) -> bool {
        if at.is_some() {
            self.anchor = at;
        }
        std::mem::replace(&mut self.mode, mode) != mode
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pad::{Config, PadEvent, Translator};
    use std::time::{Duration, Instant};

    #[test]
    fn the_last_real_input_wins() {
        let mut i = Input::new(Mode::Keyboard, Some((100, 100)));
        assert!(i.used(Mode::Pad, Some((100, 100))));
        assert!(!i.used(Mode::Pad, None));
        assert_eq!(i.moved((110, 100)), Moved::Switch);
        assert_eq!(i.mode, Mode::Mouse);
        assert_eq!(i.moved((111, 100)), Moved::Move);
        assert!(i.used(Mode::Keyboard, Some((111, 100))));
        assert!(i.used(Mode::Mouse, Some((111, 100))));
    }

    #[test]
    fn small_and_synthetic_moves_are_ignored() {
        let mut i = Input::new(Mode::Pad, Some((50, 50)));
        // Disposicao, rolagem, ativacao ou escala: a posicao no ecra e a mesma.
        for at in [(50, 50), (51, 50), (52, 51), (50, 52), (50, 50)] {
            assert_eq!(i.moved(at), Moved::Ignore, "{at:?}");
        }
        assert_eq!(i.mode, Mode::Pad);
        assert_eq!(i.moved((53, 50)), Moved::Switch);
        assert_eq!(i.moved((53, 50)), Moved::Ignore);
        // Sem referencia, o primeiro evento nao muda de modo.
        let mut i = Input::new(Mode::Keyboard, None);
        assert_eq!(i.moved((10, 10)), Moved::Ignore);
        assert_eq!(i.mode, Mode::Keyboard);
    }

    #[test]
    fn stick_noise_below_the_dead_zone_says_nothing() {
        let mut t = Translator::default();
        let cfg = Config::default();
        let start = Instant::now();
        let events: Vec<PadEvent> = (0..50)
            .flat_map(|n| {
                let v = if n % 2 == 0 { 0.12 } else { -0.12 };
                let stick = if n % 4 < 2 {
                    crate::pad::Input::StickX(v)
                } else {
                    crate::pad::Input::StickY(v)
                };
                t.step(Some(stick), &cfg, start + Duration::from_millis(n * 20))
            })
            .collect();
        assert!(events.is_empty(), "{events:?}");
    }
}

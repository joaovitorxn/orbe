//! Comando (gamepad) pelo `gilrs`: que controle esta ligado, os nomes dos botoes,
//! repeticao ao manter premido e o bloqueio quando a entrada nao e para nos.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use gilrs::{Axis, Button, EventType, Gilrs};

use crate::nav::Dir;
use crate::settings::{Buttons, ConfirmWith, Settings, Speed};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadEvent {
    Move(Dir),
    Confirm,
    Back,
    Details,
    Search,
    Prev,
    Next,
    PrevTab,
    NextTab,
    Start,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PadMsg {
    Input(PadEvent),
    /// O controle usado mais recentemente, ou nenhum.
    Device(Option<PadInfo>),
}

/* ---------- controles e nomes dos botoes ---------- */

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadKind {
    Xbox,
    PlayStation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PadInfo {
    pub name: String,
    pub kind: PadKind,
}

const SONY: u16 = 0x054c;
const MICROSOFT: u16 = 0x045e;
const GAMESIR: u16 = 0x3537;

pub fn classify(vendor: Option<u16>, name: &str) -> PadKind {
    let lower = name.to_lowercase();
    let sony_name = ["dualsense", "dualshock", "playstation", "ps4", "ps5"]
        .iter()
        .any(|w| lower.contains(w));
    match vendor {
        Some(SONY) => PadKind::PlayStation,
        Some(MICROSOFT | GAMESIR) => PadKind::Xbox,
        _ if sony_name => PadKind::PlayStation,
        _ => PadKind::Xbox,
    }
}

pub fn info(vendor: Option<u16>, product: Option<u16>, name: &str) -> PadInfo {
    let kind = classify(vendor, name);
    let lower = name.to_lowercase();
    let friendly = match (vendor, product) {
        (Some(SONY), Some(0x0ce6 | 0x0df2)) => "DualSense".to_string(),
        (Some(SONY), Some(0x05c4 | 0x09cc)) => "DualShock 4".to_string(),
        _ if lower.contains("dualsense") => "DualSense".to_string(),
        (Some(MICROSOFT), _) => "Controle Xbox".to_string(),
        _ if lower.contains("xinput") || lower.contains("xbox") => "Controle Xbox".to_string(),
        _ => {
            let trimmed = name.split_whitespace().collect::<Vec<_>>().join(" ");
            match trimmed.as_str() {
                "" => "Controle".to_string(),
                "Wireless Controller" if kind == PadKind::PlayStation => {
                    "Controle PlayStation".to_string()
                }
                _ => trimmed,
            }
        }
    };
    PadInfo {
        name: friendly,
        kind,
    }
}

/// Os ligados, do usado mais recentemente para o mais antigo.
#[derive(Default)]
pub struct Devices(Vec<(usize, PadInfo)>);

impl Devices {
    pub fn connect(&mut self, id: usize, info: PadInfo) {
        self.disconnect(id);
        self.0.insert(0, (id, info));
    }

    pub fn disconnect(&mut self, id: usize) {
        self.0.retain(|d| d.0 != id);
    }

    pub fn used(&mut self, id: usize) {
        if let Some(i) = self.0.iter().position(|d| d.0 == id) {
            let d = self.0.remove(i);
            self.0.insert(0, d);
        }
    }

    pub fn current(&self) -> Option<&PadInfo> {
        self.0.first().map(|d| &d.1)
    }
}

/// Posicao de um botao, independente do nome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    South,
    East,
    West,
    North,
    L,
    R,
    Lt,
    Rt,
    Start,
}

/// Como um botao se desenha no ecra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    /// Bola de gel (nome em `vector`) com a letra, se tiver.
    Ball(&'static str, &'static str),
    /// Pilula com texto (LB, R1).
    Pill(&'static str),
}

/// Os nomes a usar: o escolhido, ou os do controle ligado (Xbox sem nenhum).
pub fn style(choice: Buttons, connected: Option<PadKind>) -> PadKind {
    match choice {
        Buttons::Xbox => PadKind::Xbox,
        Buttons::PlayStation => PadKind::PlayStation,
        Buttons::Auto => connected.unwrap_or(PadKind::Xbox),
    }
}

pub fn label(style: PadKind, button: Btn) -> Label {
    use Label::{Ball, Pill};
    match (style, button) {
        (PadKind::Xbox, Btn::South) => Ball("pad-a", "A"),
        (PadKind::Xbox, Btn::East) => Ball("pad-b", "B"),
        (PadKind::Xbox, Btn::West) => Ball("pad-x", "X"),
        (PadKind::Xbox, Btn::North) => Ball("pad-y", "Y"),
        (PadKind::Xbox, Btn::L) => Pill("LB"),
        (PadKind::Xbox, Btn::R) => Pill("RB"),
        (PadKind::Xbox, Btn::Lt) => Pill("LT"),
        (PadKind::Xbox, Btn::Rt) => Pill("RT"),
        (PadKind::Xbox, Btn::Start) => Pill("Menu"),
        (PadKind::PlayStation, Btn::South) => Ball("pad-cross", ""),
        (PadKind::PlayStation, Btn::East) => Ball("pad-circle", ""),
        (PadKind::PlayStation, Btn::West) => Ball("pad-square", ""),
        (PadKind::PlayStation, Btn::North) => Ball("pad-triangle", ""),
        (PadKind::PlayStation, Btn::L) => Pill("L1"),
        (PadKind::PlayStation, Btn::R) => Pill("R1"),
        (PadKind::PlayStation, Btn::Lt) => Pill("L2"),
        (PadKind::PlayStation, Btn::Rt) => Pill("R2"),
        (PadKind::PlayStation, Btn::Start) => Pill("Options"),
    }
}

/// (confirmar, voltar)
pub fn confirm_back(choice: ConfirmWith) -> (Btn, Btn) {
    match choice {
        ConfirmWith::South => (Btn::South, Btn::East),
        ConfirmWith::East => (Btn::East, Btn::South),
    }
}

/* ---------- entrada ---------- */

/// Direcao mantida e quando volta a disparar.
#[derive(Default)]
pub struct Repeat {
    held: Option<(Dir, Instant)>,
}

impl Repeat {
    /// Nova direcao (ou nenhuma); devolve o passo imediato.
    pub fn set(&mut self, dir: Option<Dir>, now: Instant, first: Duration) -> Option<Dir> {
        if self.held.map(|h| h.0) == dir {
            return None;
        }
        self.held = dir.map(|d| (d, now + first));
        dir
    }

    pub fn due(&mut self, now: Instant, again: Duration) -> Option<Dir> {
        let (dir, at) = self.held.as_mut()?;
        if now < *at {
            return None;
        }
        *at = now + again;
        Some(*dir)
    }

    pub fn next(&self) -> Option<Instant> {
        self.held.map(|h| h.1)
    }
}

/// Espera depois de voltar o foco, para chegarem as leituras dos botoes premidos.
const SETTLE: Duration = Duration::from_millis(150);

/// O que a interface diz a thread do comando.
#[derive(Debug, Clone)]
pub struct Config {
    /// Janela sem foco ou jogo a correr.
    blocked: bool,
    /// Conta os bloqueios, mesmo os que passam sem a thread acordar.
    epoch: u64,
    resumed: Option<Instant>,
    threshold: f32,
    first: Duration,
    again: Duration,
    confirm: ConfirmWith,
}

impl Default for Config {
    fn default() -> Self {
        let mut c = Config {
            blocked: false,
            epoch: 0,
            resumed: None,
            threshold: 0.0,
            first: Duration::ZERO,
            again: Duration::ZERO,
            confirm: ConfirmWith::default(),
        };
        c.apply(&Settings::default());
        c
    }
}

impl Config {
    pub fn apply(&mut self, s: &Settings) {
        self.threshold = 1.0 - f32::from(s.sensitivity) / 100.0;
        let (first, again) = match s.repeat {
            Speed::Slow => (480, 190),
            Speed::Medium => (380, 130),
            Speed::Fast => (260, 80),
        };
        self.first = Duration::from_millis(first);
        self.again = Duration::from_millis(again);
        self.confirm = s.confirm;
    }

    pub fn block(&mut self, blocked: bool, now: Instant) {
        if blocked == self.blocked {
            return;
        }
        self.blocked = blocked;
        if blocked {
            self.epoch += 1;
        } else {
            self.resumed = Some(now);
        }
    }
}

pub type Shared = Arc<Mutex<Config>>;

pub fn lock(shared: &Shared) -> std::sync::MutexGuard<'_, Config> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Debug, Clone, Copy)]
pub enum Input {
    Press(Button),
    Release(Button),
    StickX(f32),
    StickY(f32),
    /// Curso dos gatilhos (0 a 1): esquerdo e direito.
    Trigger(usize, f32),
    /// Um controle saiu.
    Clear,
}

/// Um gatilho conta como premido aqui e so volta a contar depois de descer a `TRIGGER_OFF`.
const TRIGGER_ON: f32 = 0.55;
const TRIGGER_OFF: f32 = 0.30;

/// Transforma botoes em ordens. Depois de um bloqueio, so volta a aceitar quando
/// tudo estiver solto.
#[derive(Default)]
pub struct Translator {
    held: HashSet<Button>,
    stick: (f32, f32),
    triggers: [bool; 2],
    repeat: Repeat,
    waiting: bool,
    epoch: u64,
}

impl Translator {
    fn direction(&self, threshold: f32) -> Option<Dir> {
        let (x, y) = self.stick;
        let has = |b| self.held.contains(&b);
        if has(Button::DPadUp) || y > threshold {
            Some(Dir::Up)
        } else if has(Button::DPadDown) || y < -threshold {
            Some(Dir::Down)
        } else if has(Button::DPadLeft) || x < -threshold {
            Some(Dir::Left)
        } else if has(Button::DPadRight) || x > threshold {
            Some(Dir::Right)
        } else {
            None
        }
    }

    /// `input` vazio e so a passagem do tempo (repeticao).
    pub fn step(&mut self, input: Option<Input>, cfg: &Config, now: Instant) -> Vec<PadEvent> {
        if cfg.blocked || cfg.epoch != self.epoch {
            self.epoch = cfg.epoch;
            self.waiting = true;
        }
        // Avaliado antes da entrada: um toque novo ja com tudo solto conta.
        if self.waiting
            && !cfg.blocked
            && self.held.is_empty()
            && self.triggers == [false; 2]
            && self.direction(cfg.threshold).is_none()
            && cfg.resumed.is_none_or(|at| now >= at + SETTLE)
        {
            self.waiting = false;
        }
        let mut pressed = None;
        let mut pulled = None;
        match input {
            Some(Input::Trigger(side, v)) => {
                let side = side.min(1);
                if !self.triggers[side] && v >= TRIGGER_ON {
                    self.triggers[side] = true;
                    pulled = Some([PadEvent::PrevTab, PadEvent::NextTab][side]);
                } else if v <= TRIGGER_OFF {
                    self.triggers[side] = false;
                }
            }
            Some(Input::Press(b)) => {
                self.held.insert(b);
                pressed = Some(b);
            }
            Some(Input::Release(b)) => {
                self.held.remove(&b);
            }
            Some(Input::StickX(v)) => self.stick.0 = v,
            Some(Input::StickY(v)) => self.stick.1 = v,
            Some(Input::Clear) => {
                self.held.clear();
                self.stick = (0.0, 0.0);
                self.triggers = [false; 2];
            }
            None => {}
        }
        if self.waiting {
            self.repeat = Repeat::default();
            return Vec::new();
        }
        let mut out = Vec::new();
        let (confirm, back) = match cfg.confirm {
            ConfirmWith::South => (Button::South, Button::East),
            ConfirmWith::East => (Button::East, Button::South),
        };
        out.extend(pulled);
        out.extend(pressed.and_then(|b| match b {
            _ if b == confirm => Some(PadEvent::Confirm),
            _ if b == back => Some(PadEvent::Back),
            Button::West => Some(PadEvent::Details),
            Button::North => Some(PadEvent::Search),
            Button::LeftTrigger => Some(PadEvent::Prev),
            Button::RightTrigger => Some(PadEvent::Next),
            Button::Start => Some(PadEvent::Start),
            _ => None,
        }));
        let dir = self.direction(cfg.threshold);
        out.extend(self.repeat.set(dir, now, cfg.first).map(PadEvent::Move));
        out.extend(self.repeat.due(now, cfg.again).map(PadEvent::Move));
        out
    }

    pub fn wake(&self) -> Option<Instant> {
        self.repeat.next()
    }
}

pub fn start(tx: async_channel::Sender<PadMsg>, shared: Shared) {
    let run = move || {
        let mut gilrs = match Gilrs::new() {
            Ok(g) => g,
            Err(e) => {
                log::warn!("sem comando: {e}");
                return;
            }
        };
        let mut devices = Devices::default();
        for (id, g) in gilrs.gamepads() {
            devices.connect(id.into(), info(g.vendor_id(), g.product_id(), g.name()));
        }
        let mut shown = devices.current().cloned();
        if tx.send_blocking(PadMsg::Device(shown.clone())).is_err() {
            return;
        }
        let mut translator = Translator::default();
        loop {
            let now = Instant::now();
            let wait = translator.wake().map_or(Duration::from_millis(500), |at| {
                at.saturating_duration_since(now)
            });
            let event = gilrs.next_event_blocking(Some(wait.max(Duration::from_millis(5))));
            let mut input = None;
            if let Some(event) = event {
                let id = usize::from(event.id);
                match event.event {
                    EventType::Connected => {
                        let g = gilrs.gamepad(event.id);
                        devices.connect(id, info(g.vendor_id(), g.product_id(), g.name()));
                    }
                    EventType::Disconnected => {
                        devices.disconnect(id);
                        input = Some(Input::Clear);
                    }
                    // Os gatilhos leem-se pelo curso, com o nosso limiar.
                    EventType::ButtonPressed(Button::LeftTrigger2 | Button::RightTrigger2, _)
                    | EventType::ButtonReleased(Button::LeftTrigger2 | Button::RightTrigger2, _) => {
                    }
                    EventType::ButtonChanged(b, v, _)
                        if matches!(b, Button::LeftTrigger2 | Button::RightTrigger2) =>
                    {
                        if v > TRIGGER_ON {
                            devices.used(id);
                        }
                        let side = usize::from(b == Button::RightTrigger2);
                        input = Some(Input::Trigger(side, v));
                    }
                    EventType::ButtonPressed(b, _) => {
                        devices.used(id);
                        input = Some(Input::Press(b));
                    }
                    EventType::ButtonReleased(b, _) => input = Some(Input::Release(b)),
                    EventType::AxisChanged(axis, v, _) => {
                        if v.abs() > 0.6 {
                            devices.used(id);
                        }
                        match axis {
                            Axis::LeftStickX => input = Some(Input::StickX(v)),
                            Axis::LeftStickY => input = Some(Input::StickY(v)),
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            if devices.current() != shown.as_ref() {
                shown = devices.current().cloned();
                if tx.send_blocking(PadMsg::Device(shown.clone())).is_err() {
                    return;
                }
            }
            let cfg = lock(&shared).clone();
            for e in translator.step(input, &cfg, Instant::now()) {
                if tx.send_blocking(PadMsg::Input(e)).is_err() {
                    return;
                }
            }
        }
    };
    if let Err(e) = std::thread::Builder::new()
        .name("comando".into())
        .spawn(run)
    {
        log::warn!("{e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn hold_repeats_after_delay() {
        let t = Instant::now();
        let (first, again) = (ms(380), ms(130));
        let mut r = Repeat::default();
        assert_eq!(r.set(Some(Dir::Down), t, first), Some(Dir::Down));
        assert_eq!(r.set(Some(Dir::Down), t, first), None);
        assert_eq!(r.due(t + ms(300), again), None);
        assert_eq!(r.due(t + ms(390), again), Some(Dir::Down));
        assert_eq!(r.due(t + ms(400), again), None);
        assert_eq!(r.due(t + ms(540), again), Some(Dir::Down));
        r.set(None, t, first);
        assert_eq!(r.due(t + ms(2000), again), None);
    }

    #[test]
    fn devices_and_button_names() {
        let ps = info(Some(SONY), Some(0x0ce6), "Wireless Controller");
        assert_eq!(
            (ps.name.as_str(), ps.kind),
            ("DualSense", PadKind::PlayStation)
        );
        let xbox = info(Some(MICROSOFT), Some(0x028e), "Controller (XInput)");
        assert_eq!(
            (xbox.name.as_str(), xbox.kind),
            ("Controle Xbox", PadKind::Xbox)
        );
        let sir = info(Some(GAMESIR), None, "  GameSir  Nova ");
        assert_eq!(
            (sir.name.as_str(), sir.kind),
            ("GameSir Nova", PadKind::Xbox)
        );

        let mut d = Devices::default();
        d.connect(0, xbox.clone());
        d.connect(1, ps.clone());
        assert_eq!(d.current(), Some(&ps));
        d.used(0);
        assert_eq!(d.current(), Some(&xbox));
        d.disconnect(0);
        assert_eq!(d.current(), Some(&ps));
        d.disconnect(1);
        assert_eq!(d.current(), None);

        assert_eq!(style(Buttons::Auto, None), PadKind::Xbox);
        assert_eq!(
            style(Buttons::Auto, Some(PadKind::PlayStation)),
            PadKind::PlayStation
        );
        assert_eq!(
            style(Buttons::Xbox, Some(PadKind::PlayStation)),
            PadKind::Xbox
        );
        assert_eq!(label(PadKind::Xbox, Btn::South), Label::Ball("pad-a", "A"));
        assert_eq!(label(PadKind::Xbox, Btn::R), Label::Pill("RB"));
        assert_eq!(
            label(PadKind::PlayStation, Btn::South),
            Label::Ball("pad-cross", "")
        );
        assert_eq!(label(PadKind::PlayStation, Btn::L), Label::Pill("L1"));
    }

    fn press(t: &mut Translator, c: &Config, b: Button, at: Instant) -> Vec<PadEvent> {
        t.step(Some(Input::Press(b)), c, at)
    }

    fn release(t: &mut Translator, c: &Config, b: Button, at: Instant) -> Vec<PadEvent> {
        t.step(Some(Input::Release(b)), c, at)
    }

    #[test]
    fn triggers_fire_once_past_the_threshold_with_hysteresis() {
        let now = Instant::now();
        let cfg = Config::default();
        let mut t = Translator::default();
        let mut pull = |side, v| t.step(Some(Input::Trigger(side, v)), &cfg, now);
        assert!(pull(0, 0.4).is_empty());
        assert_eq!(pull(0, 0.6), [PadEvent::PrevTab]);
        // A tremer a volta do limiar nao repete.
        for v in [0.5, 0.6, 0.45, 0.9, 0.31] {
            assert!(pull(0, v).is_empty(), "{v}");
        }
        assert!(pull(0, 0.2).is_empty());
        assert_eq!(pull(0, 0.7), [PadEvent::PrevTab]);
        assert_eq!(pull(1, 1.0), [PadEvent::NextTab]);
    }

    #[test]
    fn confirm_and_back_swap() {
        let now = Instant::now();
        let mut s = Settings::default();
        let mut cfg = Config::default();
        let mut t = Translator::default();
        assert_eq!(press(&mut t, &cfg, Button::South, now), [PadEvent::Confirm]);
        release(&mut t, &cfg, Button::South, now);
        s.confirm = ConfirmWith::East;
        cfg.apply(&s);
        assert_eq!(press(&mut t, &cfg, Button::South, now), [PadEvent::Back]);
        release(&mut t, &cfg, Button::South, now);
        assert_eq!(press(&mut t, &cfg, Button::East, now), [PadEvent::Confirm]);
        assert_eq!(confirm_back(ConfirmWith::East), (Btn::East, Btn::South));
    }

    #[test]
    fn after_focus_returns_buttons_must_be_released_first() {
        let t0 = Instant::now();
        let mut cfg = Config::default();
        let mut t = Translator::default();
        cfg.block(true, t0);
        assert!(press(&mut t, &cfg, Button::South, t0).is_empty());
        assert!(press(&mut t, &cfg, Button::DPadDown, t0).is_empty());

        // O foco volta com os botoes ainda em baixo: nem repeticao.
        cfg.block(false, t0 + ms(10));
        assert!(t.step(None, &cfg, t0 + ms(900)).is_empty());
        release(&mut t, &cfg, Button::South, t0 + ms(950));
        assert!(press(&mut t, &cfg, Button::North, t0 + ms(960)).is_empty());
        release(&mut t, &cfg, Button::North, t0 + ms(970));
        release(&mut t, &cfg, Button::DPadDown, t0 + ms(980));
        assert_eq!(
            press(&mut t, &cfg, Button::South, t0 + ms(1000)),
            [PadEvent::Confirm]
        );
    }

    #[test]
    fn a_block_the_thread_never_saw_still_settles() {
        let t0 = Instant::now();
        let mut cfg = Config::default();
        let mut t = Translator::default();
        cfg.block(true, t0);
        cfg.block(false, t0 + ms(5));
        // Uma leitura atrasada de um botao que ja estava premido.
        assert!(press(&mut t, &cfg, Button::South, t0 + ms(20)).is_empty());
        release(&mut t, &cfg, Button::South, t0 + ms(400));
        assert_eq!(
            press(&mut t, &cfg, Button::South, t0 + ms(500)),
            [PadEvent::Confirm]
        );
    }

    #[test]
    fn sensitivity_sets_the_stick_threshold() {
        let now = Instant::now();
        let mut s = Settings::default();
        let mut cfg = Config::default();
        for (level, moves) in [(25, false), (45, false), (65, true)] {
            s.sensitivity = level;
            cfg.apply(&s);
            let mut t = Translator::default();
            let out = t.step(Some(Input::StickY(0.45)), &cfg, now);
            assert_eq!(!out.is_empty(), moves, "{level:?}");
        }
    }
}

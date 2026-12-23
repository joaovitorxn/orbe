//! Som: uma thread propria com os ciclos de musica e os efeitos, feitos a partir do
//! motor do mockup (ver `tools/bake.js`).

use std::io::Cursor;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sfx {
    Move,
    Select,
    Back,
    Tab,
    Open,
    Close,
    Alert,
    Error,
    Toggle,
    Type,
    Connect,
    Connected,
    Launch,
    Notify,
    Found,
    Slide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    Login,
    Main,
    /// Ha um jogo aberto: a musica pausa.
    Game,
}

#[derive(Debug)]
pub enum Sound {
    Config {
        music: bool,
        sfx: bool,
        music_volume: u8,
        sfx_volume: u8,
    },
    Scene(Scene),
    /// Se o som se ouve: falso com a janela escondida (ou sem foco, se assim pedido).
    Visible(bool),
    Sfx(Sfx),
}

macro_rules! ogg {
    ($n:literal) => {
        include_bytes!(concat!("../assets/sound/", $n, ".ogg")).as_slice()
    };
}

fn bytes(s: Sfx, variant: usize) -> &'static [u8] {
    match s {
        Sfx::Move => [ogg!("move0"), ogg!("move1"), ogg!("move2")][variant % 3],
        Sfx::Select => ogg!("select"),
        Sfx::Back => ogg!("back"),
        Sfx::Tab => ogg!("tab"),
        Sfx::Open => ogg!("open"),
        Sfx::Close => ogg!("close"),
        Sfx::Alert => ogg!("alert"),
        Sfx::Error => ogg!("error"),
        Sfx::Toggle => ogg!("toggle"),
        Sfx::Type => ogg!("type"),
        Sfx::Connect => ogg!("connect"),
        Sfx::Connected => ogg!("connected"),
        Sfx::Launch => ogg!("launch"),
        Sfx::Notify => ogg!("notify"),
        Sfx::Found => ogg!("found"),
        Sfx::Slide => ogg!("slide"),
    }
}

pub struct Audio {
    tx: Option<Sender<Sound>>,
}

impl Audio {
    pub fn start(muted: bool) -> Audio {
        if muted {
            return Audio { tx: None };
        }
        let (tx, rx) = channel();
        let thread = std::thread::Builder::new()
            .name("som".into())
            .spawn(move || run(&rx));
        Audio {
            tx: thread.is_ok().then_some(tx),
        }
    }

    pub fn send(&self, s: Sound) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(s);
        }
    }
}

/// Ganho do mockup: os ficheiros foram gravados com o volume a 100.
fn gain(volume: u8) -> f32 {
    (f32::from(volume) / 100.0).powf(1.5)
}

struct Loop {
    data: &'static [u8],
    player: Option<Player>,
    level: f32,
}

impl Loop {
    fn step(&mut self, sink: &MixerDeviceSink, wanted: bool, volume: f32, dt: f32) {
        let target = f32::from(u8::from(wanted));
        // Passagem de 1,2 s entre a musica da entrada e a principal.
        let step = dt / 1.2;
        self.level = if target > self.level {
            (self.level + step).min(target)
        } else {
            (self.level - step).max(target)
        };
        if wanted && self.player.is_none() {
            match Decoder::new_looped(Cursor::new(self.data)) {
                Ok(src) => {
                    let p = Player::connect_new(sink.mixer());
                    p.set_volume(0.0);
                    p.append(src);
                    self.player = Some(p);
                }
                Err(e) => log::warn!("musica: {e}"),
            }
        }
        if let Some(p) = &self.player {
            p.set_volume(self.level * volume);
            if self.level <= 0.0 && !wanted {
                self.player = None;
            }
        }
    }
}

const IDLE: Duration = Duration::from_secs(3);

/// Abre a saida de som se ainda nao estiver aberta.
fn open<'a>(
    sink: &'a mut Option<MixerDeviceSink>,
    failed: &mut bool,
) -> Option<&'a MixerDeviceSink> {
    if sink.is_none() && !*failed {
        match DeviceSinkBuilder::open_default_sink() {
            Ok(mut s) => {
                s.log_on_drop(false);
                *sink = Some(s);
            }
            Err(e) => {
                log::warn!("sem som: {e}");
                *failed = true;
            }
        }
    }
    sink.as_ref()
}

fn run(rx: &Receiver<Sound>) {
    // A saida fecha-se com um jogo aberto ou a janela escondida: nao gasta nada.
    let mut sink: Option<MixerDeviceSink> = None;
    let mut idle_since = Instant::now();
    let mut failed = false;
    let mut fading = false;

    let mut music = true;
    let mut sfx = true;
    let (mut music_volume, mut sfx_volume) = (gain(60), gain(70));
    let mut scene = Scene::Login;
    let mut visible = true;
    let mut login = Loop {
        data: ogg!("login"),
        player: None,
        level: 0.0,
    };
    let mut main = Loop {
        data: ogg!("main"),
        player: None,
        level: 0.0,
    };
    let mut effects: Vec<Player> = Vec::new();
    let mut last: Vec<(Sfx, Instant)> = Vec::new();
    let mut duck_until = Instant::now();
    let mut tick = Instant::now();
    let mut variant = 0;

    loop {
        // So acorda amiude enquanto ha algo a mudar.
        let wait = if fading || !effects.is_empty() || Instant::now() < duck_until {
            Duration::from_millis(40)
        } else if sink.is_some() && (!visible || scene == Scene::Game) {
            IDLE
        } else {
            Duration::from_secs(3600)
        };
        match rx.recv_timeout(wait) {
            Ok(Sound::Config {
                music: m,
                sfx: s,
                music_volume: mv,
                sfx_volume: sv,
            }) => {
                (music, sfx, music_volume, sfx_volume) = (m, s, gain(mv), gain(sv));
            }
            Ok(Sound::Scene(s)) => scene = s,
            Ok(Sound::Visible(v)) => visible = v,
            Ok(Sound::Sfx(s)) => {
                let now = Instant::now();
                let gap = match s {
                    Sfx::Move | Sfx::Type => 40,
                    Sfx::Toggle | Sfx::Tab => 60,
                    _ => 90,
                };
                let recent = last
                    .iter()
                    .any(|(k, at)| *k == s && now.duration_since(*at) < Duration::from_millis(gap));
                if sfx && visible && !recent {
                    last.retain(|(k, _)| *k != s);
                    last.push((s, now));
                    variant += 1;
                    if let Some(out) = open(&mut sink, &mut failed)
                        && let Ok(src) = Decoder::new(Cursor::new(bytes(s, variant)))
                    {
                        let p = Player::connect_new(out.mixer());
                        p.set_volume(sfx_volume);
                        p.append(src);
                        effects.push(p);
                    }
                    let duck = match s {
                        Sfx::Connect => 1200,
                        Sfx::Connected | Sfx::Launch => 1500,
                        Sfx::Alert => 700,
                        _ => 0,
                    };
                    if duck > 0 {
                        duck_until = duck_until.max(now + Duration::from_millis(duck));
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let now = Instant::now();
        let dt = now.duration_since(tick).as_secs_f32().min(0.05);
        tick = now;
        effects.retain(|p| !p.empty());
        let on = music && visible && music_volume > 0.0;
        let volume = music_volume * if now < duck_until { 0.7 } else { 1.0 };
        let loops = [
            (&mut login, on && scene == Scene::Login),
            (&mut main, on && scene == Scene::Main),
        ];
        fading = false;
        for (l, wanted) in loops {
            let out = if wanted {
                open(&mut sink, &mut failed)
            } else {
                sink.as_ref()
            };
            if let Some(out) = out {
                l.step(out, wanted, volume, dt);
                fading |= l.player.is_some() && l.level != f32::from(u8::from(wanted));
            }
        }
        let silent = effects.is_empty() && login.player.is_none() && main.player.is_none();
        if !silent || (visible && scene != Scene::Game) {
            idle_since = now;
        } else if now.duration_since(idle_since) >= IDLE {
            sink = None;
        }
    }
}

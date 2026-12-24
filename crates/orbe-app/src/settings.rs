//! Ajustes: valores tipados, leitura e escrita na base de dados e o que cada linha faz.
//! Um valor desconhecido ou estragado volta ao de fabrica.

use orbe_core::LauncherId;

use crate::action::Section;
use crate::i18n::{self, strings as msg};
use crate::library::SortBy;
use crate::slider::{self, Range};
/// O nome de quem nao escreveu nenhum, tal como se grava.
pub const DEFAULT_NAME: &str = "Jogador";

/// Uma escolha entre poucas: id guardado e a funcao que diz o texto.
macro_rules! choice {
    ($name:ident = $default:ident {
        $($var:ident => ($id:literal, $label:expr)),+ $(,)?
    }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($var),+
        }

        impl Default for $name {
            fn default() -> Self {
                $name::$default
            }
        }

        impl $name {
            pub const ALL: &[$name] = &[$($name::$var),+];
            pub fn id(self) -> &'static str {
                match self { $($name::$var => $id),+ }
            }
            // Nem todas as escolhas se escrevem (os botoes desenham-se).
            #[allow(dead_code)]
            pub fn label(self) -> &'static str {
                match self { $($name::$var => ($label)()),+ }
            }
            pub fn from_id(s: &str) -> Option<$name> {
                Self::ALL.iter().copied().find(|v| v.id() == s)
            }
            #[allow(dead_code)] // Nem todas as escolhas andam as setas.
            pub fn step(self, d: i8) -> $name {
                cycle(Self::ALL, self, d)
            }
        }
    };
}

/// Os nomes das marcas nao se traduzem.
fn xbox() -> &'static str {
    "Xbox"
}
fn playstation() -> &'static str {
    "PlayStation"
}
/// Escolhas que se desenham em vez de se escreverem.
fn drawn() -> &'static str {
    ""
}

/// "Windows" e uma marca; "Orbe" tambem.
fn orbe() -> &'static str {
    "Orbe"
}
fn windows() -> &'static str {
    "Windows"
}

choice!(Bar = Orbe { Orbe => ("orbe", orbe), Windows => ("windows", windows) });
choice!(Motion = Auto {
    Auto => ("auto", msg::automatic), On => ("on", msg::motion_on), Off => ("off", msg::motion_off),
});
choice!(Tint = Steel {
    Steel => ("aco", msg::tint_steel), Mist => ("nevoa", msg::tint_mist),
    Abyss => ("abismo", msg::tint_abyss), Aurora => ("aurora", msg::tint_aurora),
    Lagoon => ("lagoa", msg::tint_lagoon), Amethyst => ("ametista", msg::tint_amethyst),
    Graphite => ("grafite", msg::tint_graphite), Dusk => ("crepusculo", msg::tint_dusk),
});
choice!(Mode = Light {
    Light => ("claro", msg::mode_light), Dark => ("escuro", msg::mode_dark),
    Auto => ("auto", msg::automatic),
});
choice!(StartAt = Login {
    Login => ("entrada", msg::start_login), Home => ("inicio", msg::home),
});
choice!(OnLaunch = Minimize {
    Minimize => ("minimizar", msg::minimize), Keep => ("manter", msg::keep_open),
});
choice!(OnExit = Return {
    Return => ("voltar", msg::return_to_orbe), Nothing => ("nada", msg::do_nothing),
});
choice!(Clock = H24 { H24 => ("24", msg::hours24), H12 => ("12", msg::hours12) });
choice!(Buttons = Auto {
    Auto => ("auto", msg::automatic), Xbox => ("xbox", xbox), PlayStation => ("ps", playstation),
});
// O botao que confirma: o de baixo (A, cruz) ou o da direita (B, circulo).
choice!(ConfirmWith = South { South => ("sul", drawn), East => ("leste", drawn) });
choice!(Speed = Medium {
    Slow => ("lenta", msg::slow), Medium => ("media", msg::medium), Fast => ("rapida", msg::fast),
});

/// Os tres niveis antigos da sensibilidade do analogico, em percentagem.
const LEVELS: [(&str, u8); 3] = [("baixa", 25), ("media", 45), ("alta", 65)];

/// Guarda os niveis antigos pelo nome, para versoes anteriores os lerem.
fn stick_id(value: u8) -> String {
    LEVELS
        .iter()
        .find(|l| l.1 == value)
        .map_or_else(|| value.to_string(), |l| l.0.to_string())
}

fn stick_from(id: &str) -> Option<u8> {
    LEVELS
        .iter()
        .find(|l| l.0 == id)
        .map(|l| l.1)
        .or_else(|| on_grid(slider::STICK, id.parse().ok()?))
}

/// O valor, se estiver dentro dos limites e num passo certo.
fn on_grid(range: Range, v: u16) -> Option<u8> {
    let v = u8::try_from(v).ok()?;
    ((range.min..=range.max).contains(&v) && (v - range.min).is_multiple_of(range.step))
        .then_some(v)
}

/// O valor seguinte (ou anterior) de uma lista, a dar a volta.
fn cycle<T: Copy + PartialEq>(all: &[T], now: T, d: i8) -> T {
    let n = all.len() as isize;
    let i = all.iter().position(|&v| v == now).unwrap_or(0) as isize;
    all[(i + isize::from(d)).rem_euclid(n) as usize]
}

choice! {
    Avatar = Peixe {
        Peixe => ("peixe", msg::avatar_fish),
        Orbe => ("orbe", msg::avatar_orbe),
        Planeta => ("planeta", msg::avatar_planet),
        Cometa => ("cometa", msg::avatar_comet),
        Cristal => ("cristal", msg::avatar_crystal),
        AguaViva => ("agua-viva", msg::avatar_jellyfish),
        Golfinho => ("golfinho", msg::avatar_dolphin),
        Robo => ("robo", msg::avatar_robot),
        Disco => ("disco", msg::avatar_disc),
        Nave => ("nave", msg::avatar_ship),
        Concha => ("concha", msg::avatar_shell),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// "Automatico" (o do Windows) ou um dos seis.
    pub language: i18n::Choice,
    /// Launchers escondidos do Orbe (os outros, mesmo os novos, aparecem).
    pub off: Vec<LauncherId>,
    pub name: String,
    pub avatar: Avatar,
    pub start: StartAt,
    pub on_launch: OnLaunch,
    pub on_exit: OnExit,
    /// Fechar a janela deixa o Orbe na bandeja do Windows.
    pub close_to_tray: bool,
    pub confirm_quit: bool,
    pub clock: Clock,
    /// Sem isto o Orbe so usa a rede quando se pede.
    pub check_updates: bool,

    pub grid: bool,
    pub sort: SortBy,
    pub join: bool,
    /// Launcher dos jogos repetidos sem escolha propria; `None` = o ultimo usado.
    pub preferred: Option<LauncherId>,
    pub show_hidden: bool,
    pub scan_on_start: bool,

    pub music: bool,
    pub sfx: bool,
    pub music_volume: u8,
    pub sfx_volume: u8,
    pub background_sound: bool,

    pub scale: u8,
    /// A barra de cima: a do Orbe ou a do Windows.
    pub bar: Bar,
    /// "Abrir em tela cheia".
    pub fullscreen_start: bool,
    pub animation: Motion,
    pub mode: Mode,
    pub tint: Tint,
    pub rotate: bool,

    pub buttons: Buttons,
    pub confirm: ConfirmWith,
    /// Sensibilidade do analogico, 20 a 80.
    pub sensitivity: u8,
    pub repeat: Speed,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: i18n::Choice::default(),
            off: Vec::new(),
            name: DEFAULT_NAME.into(),
            avatar: Avatar::default(),
            start: StartAt::default(),
            on_launch: OnLaunch::default(),
            on_exit: OnExit::default(),
            close_to_tray: true,
            confirm_quit: true,
            check_updates: true,
            clock: Clock::default(),
            grid: false,
            sort: SortBy::default(),
            join: true,
            preferred: None,
            show_hidden: false,
            scan_on_start: true,
            music: true,
            sfx: true,
            music_volume: 60,
            sfx_volume: 70,
            background_sound: true,
            scale: 100,
            bar: Bar::default(),
            fullscreen_start: false,
            animation: Motion::default(),
            mode: Mode::default(),
            tint: Tint::default(),
            rotate: true,
            buttons: Buttons::default(),
            confirm: ConfirmWith::default(),
            sensitivity: 45,
            repeat: Speed::default(),
        }
    }
}

impl Settings {
    pub fn load(get: impl Fn(&str) -> Option<String>) -> Settings {
        let d = Settings::default();
        let flag = |key: &str, default: bool| match get(key).as_deref() {
            Some("1") => true,
            Some("0") => false,
            _ => default,
        };
        let volume = |key: &str, default: u8| {
            get(key)
                .and_then(|v| v.parse::<u8>().ok())
                .filter(|v| *v <= 100)
                .unwrap_or(default)
        };
        macro_rules! pick {
            ($t:ident, $key:literal) => {
                get($key).and_then(|v| $t::from_id(&v)).unwrap_or_default()
            };
        }
        // Antes guardava-se "1"/"0"; "1" seguia o Windows, como o automatico.
        let animation = match get("animation").as_deref() {
            Some("0") => Motion::Off,
            Some(v) => Motion::from_id(v).unwrap_or_default(),
            None => Motion::default(),
        };
        let off = get("launchers_off").unwrap_or_default();
        Settings {
            language: get(i18n::KEY)
                .and_then(|v| i18n::Choice::from_id(&v))
                .unwrap_or_default(),
            off: LauncherId::EVERY
                .into_iter()
                .filter(|&l| off.split(',').any(|v| v == l.key()))
                .collect(),
            name: get("name")
                .filter(|n| !n.trim().is_empty())
                .unwrap_or(d.name),
            avatar: pick!(Avatar, "avatar"),
            start: pick!(StartAt, "start"),
            on_launch: pick!(OnLaunch, "on_launch"),
            on_exit: pick!(OnExit, "on_exit"),
            close_to_tray: flag("close_to_tray", d.close_to_tray),
            confirm_quit: flag("confirm_quit", d.confirm_quit),
            clock: pick!(Clock, "clock"),
            check_updates: flag("check_updates", d.check_updates),
            grid: flag("grid", d.grid),
            sort: SortBy::from_id(&get("sort").unwrap_or_default()),
            join: flag("join", d.join),
            preferred: get("preferred")
                .and_then(|v| LauncherId::EVERY.into_iter().find(|&l| l.key() == v)),
            show_hidden: flag("show_hidden", d.show_hidden),
            scan_on_start: flag("scan_on_start", d.scan_on_start),
            music: flag("music", d.music),
            sfx: flag("sfx", d.sfx),
            music_volume: volume("music_volume", d.music_volume),
            sfx_volume: volume("sfx_volume", d.sfx_volume),
            background_sound: flag("background_sound", d.background_sound),
            scale: get("scale")
                .and_then(|v| on_grid(slider::SCALE, v.parse().ok()?))
                .unwrap_or(d.scale),
            bar: pick!(Bar, "title_bar"),
            fullscreen_start: flag("fullscreen", d.fullscreen_start),
            animation,
            mode: pick!(Mode, "mode"),
            tint: pick!(Tint, "tint"),
            rotate: flag("rotate", d.rotate),
            buttons: pick!(Buttons, "pad_buttons"),
            confirm: pick!(ConfirmWith, "pad_confirm"),
            sensitivity: get("pad_stick")
                .and_then(|v| stick_from(&v))
                .unwrap_or(d.sensitivity),
            repeat: pick!(Speed, "pad_repeat"),
        }
    }

    /// Chave e valor de cada ajuste (o nome grava-se a parte).
    pub fn entries(&self) -> Vec<(&'static str, String)> {
        let b = |v: bool| String::from(if v { "1" } else { "0" });
        let s = |v: &str| v.to_string();
        let off: Vec<&str> = self.off.iter().map(|&l| l.key()).collect();
        vec![
            (i18n::KEY, s(self.language.id())),
            ("launchers_off", off.join(",")),
            ("avatar", s(self.avatar.id())),
            ("start", s(self.start.id())),
            ("on_launch", s(self.on_launch.id())),
            ("on_exit", s(self.on_exit.id())),
            ("close_to_tray", b(self.close_to_tray)),
            ("confirm_quit", b(self.confirm_quit)),
            ("clock", s(self.clock.id())),
            ("check_updates", b(self.check_updates)),
            ("grid", b(self.grid)),
            ("sort", s(self.sort.id())),
            ("join", b(self.join)),
            (
                "preferred",
                s(self.preferred.map_or("ultimo", LauncherId::key)),
            ),
            ("show_hidden", b(self.show_hidden)),
            ("scan_on_start", b(self.scan_on_start)),
            ("music", b(self.music)),
            ("sfx", b(self.sfx)),
            ("music_volume", self.music_volume.to_string()),
            ("sfx_volume", self.sfx_volume.to_string()),
            ("background_sound", b(self.background_sound)),
            ("scale", self.scale.to_string()),
            ("title_bar", s(self.bar.id())),
            ("fullscreen", b(self.fullscreen_start)),
            ("animation", s(self.animation.id())),
            ("mode", s(self.mode.id())),
            ("tint", s(self.tint.id())),
            ("rotate", b(self.rotate)),
            ("pad_buttons", s(self.buttons.id())),
            ("pad_confirm", s(self.confirm.id())),
            ("pad_stick", stick_id(self.sensitivity)),
            ("pad_repeat", s(self.repeat.id())),
        ]
    }

    /// O launcher aparece no Orbe?
    pub fn shows(&self, id: LauncherId) -> bool {
        !self.off.contains(&id)
    }

    pub fn set_shown(&mut self, id: LauncherId, shown: bool) {
        self.off.retain(|&l| l != id);
        if !shown {
            self.off.push(id);
            self.off.sort();
        }
    }

    /// O nome a mostrar: quem nao escreveu nenhum le "Jogador" no seu idioma.
    pub fn shown_name(&self) -> &str {
        if self.name == DEFAULT_NAME {
            msg::player()
        } else {
            &self.name
        }
    }

    /// Ajustes de fabrica, mantendo o idioma, o nome, o avatar e os launchers escolhidos.
    pub fn reset(&self) -> Settings {
        Settings {
            language: self.language,
            off: self.off.clone(),
            name: self.name.clone(),
            avatar: self.avatar,
            ..Settings::default()
        }
    }

    /// Valor de um controle deslizante.
    pub fn level(&self, setting: Setting) -> u8 {
        match setting {
            Setting::Scale => self.scale,
            Setting::MusicVolume => self.music_volume,
            Setting::SfxVolume => self.sfx_volume,
            Setting::Sensitivity => self.sensitivity,
            _ => 0,
        }
    }

    pub fn set_level(&mut self, setting: Setting, value: u8) {
        match setting {
            Setting::Scale => self.scale = value,
            Setting::MusicVolume => self.music_volume = value,
            Setting::SfxVolume => self.sfx_volume = value,
            Setting::Sensitivity => self.sensitivity = value,
            _ => {}
        }
    }

    /// Muda um valor. `d` e +1 ou -1; `wrap` faz os numeros darem a volta.
    /// O arranque com o Windows e a tela cheia sao tratados por quem chama.
    pub fn step(&mut self, setting: Setting, d: i8, wrap: bool, launchers: &[LauncherId]) {
        if let Some(range) = setting.range() {
            let v = self.level(setting);
            let next = match v {
                _ if wrap && d > 0 && v >= range.max => range.min,
                _ if wrap && d < 0 && v <= range.min => range.max,
                _ => range.nudge(v, i32::from(d)),
            };
            self.set_level(setting, next);
            return;
        }
        match setting {
            Setting::AutoStart | Setting::Fullscreen => {}
            Setting::Language => self.language = self.language.step(d),
            Setting::StartAt => self.start = self.start.step(d),
            Setting::OnLaunch => self.on_launch = self.on_launch.step(d),
            Setting::OnExit => self.on_exit = self.on_exit.step(d),
            Setting::CloseToTray => self.close_to_tray = !self.close_to_tray,
            Setting::ConfirmQuit => self.confirm_quit = !self.confirm_quit,
            Setting::CheckUpdates => self.check_updates = !self.check_updates,
            Setting::Clock => self.clock = self.clock.step(d),
            Setting::Layout => self.grid = !self.grid,
            Setting::Order => {
                const ORDER: [SortBy; 3] = [SortBy::Recent, SortBy::Name, SortBy::Hours];
                self.sort = cycle(&ORDER, self.sort, d);
            }
            Setting::Join => self.join = !self.join,
            Setting::Preferred => {
                let mut all = vec![None];
                all.extend(launchers.iter().map(|&l| Some(l)));
                self.preferred = cycle(&all, self.preferred, d);
            }
            Setting::Hidden => self.show_hidden = !self.show_hidden,
            Setting::ScanOnStart => self.scan_on_start = !self.scan_on_start,
            Setting::Music => self.music = !self.music,
            Setting::Sfx => self.sfx = !self.sfx,
            Setting::Background => self.background_sound = !self.background_sound,
            Setting::FullscreenStart => self.fullscreen_start = !self.fullscreen_start,
            Setting::Bar => self.bar = self.bar.step(d),
            Setting::Animation => self.animation = self.animation.step(d),
            Setting::Mode => self.mode = self.mode.step(d),
            Setting::Tint => self.tint = self.tint.step(d),
            Setting::Rotate => self.rotate = !self.rotate,
            Setting::Buttons => self.buttons = self.buttons.step(d),
            Setting::ConfirmWith => self.confirm = self.confirm.step(d),
            Setting::Repeat => self.repeat = self.repeat.step(d),
            Setting::Scale | Setting::MusicVolume | Setting::SfxVolume | Setting::Sensitivity => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Language,
    AutoStart,
    StartAt,
    OnLaunch,
    OnExit,
    CloseToTray,
    ConfirmQuit,
    Clock,
    CheckUpdates,
    Layout,
    Order,
    Join,
    Preferred,
    Hidden,
    ScanOnStart,
    Music,
    MusicVolume,
    Sfx,
    SfxVolume,
    Background,
    /// A barra de titulo: a do Orbe ou a do Windows.
    Bar,
    Scale,
    Fullscreen,
    FullscreenStart,
    Animation,
    Mode,
    Tint,
    Rotate,
    Buttons,
    ConfirmWith,
    Sensitivity,
    Repeat,
}

impl Setting {
    /// Os limites, se for um controle deslizante.
    pub fn range(self) -> Option<Range> {
        match self {
            Setting::Scale => Some(slider::SCALE),
            Setting::MusicVolume | Setting::SfxVolume => Some(slider::VOLUME),
            Setting::Sensitivity => Some(slider::STICK),
            _ => None,
        }
    }

    /// (nome na linha, frase da faixa de contexto)
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Setting::Language => (msg::language(), msg::language_desc()),
            Setting::AutoStart => (msg::autostart(), msg::autostart_desc()),
            Setting::StartAt => (msg::start_at(), msg::start_at_desc()),
            Setting::OnLaunch => (msg::on_launch(), msg::on_launch_desc()),
            Setting::OnExit => (msg::on_exit(), msg::on_exit_desc()),
            Setting::CloseToTray => (msg::close_to_tray(), msg::close_to_tray_desc()),
            Setting::ConfirmQuit => (msg::confirm_quit(), msg::confirm_quit_desc()),
            Setting::Clock => (msg::clock(), msg::clock_desc()),
            Setting::CheckUpdates => (msg::check_updates(), msg::check_updates_desc()),
            Setting::Layout => (msg::layout(), msg::layout_desc()),
            Setting::Order => (msg::order(), msg::order_desc()),
            Setting::Join => (msg::join(), msg::join_desc()),
            Setting::Preferred => (msg::preferred(), msg::preferred_desc()),
            Setting::Hidden => (msg::hidden_games(), msg::hidden_games_desc()),
            Setting::ScanOnStart => (msg::scan_on_start(), msg::scan_on_start_desc()),
            Setting::Music => (msg::music(), msg::music_desc()),
            Setting::MusicVolume => (msg::music_volume(), msg::music_volume_desc()),
            Setting::Sfx => (msg::sfx(), msg::sfx_desc()),
            Setting::SfxVolume => (msg::sfx_volume(), msg::sfx_volume_desc()),
            Setting::Background => (msg::background_sound(), msg::background_sound_desc()),
            Setting::Scale => (msg::scale(), msg::scale_desc()),
            Setting::Bar => (msg::title_bar(), msg::title_bar_desc()),
            Setting::Fullscreen => (msg::fullscreen(), msg::fullscreen_desc()),
            Setting::FullscreenStart => (msg::fullscreen_start(), msg::fullscreen_start_desc()),
            Setting::Animation => (msg::animation(), msg::animation_desc()),
            Setting::Mode => (msg::mode(), msg::mode_desc()),
            Setting::Tint => (msg::theme(), msg::theme_desc()),
            Setting::Rotate => (msg::rotate(), msg::rotate_desc()),
            Setting::Buttons => (msg::buttons(), msg::buttons_desc()),
            Setting::ConfirmWith => (msg::confirm_with(), msg::confirm_with_desc()),
            Setting::Sensitivity => (msg::sensitivity(), msg::sensitivity_desc()),
            Setting::Repeat => (msg::repeat(), msg::repeat_desc()),
        }
    }
}

/// O nome de um grupo da folha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Language,
    Profile,
    Startup,
    InGame,
    Program,
    View,
    Games,
    Music,
    Effects,
    Appearance,
    Screen,
    Controller,
    Buttons,
}

impl Group {
    pub fn label(self) -> &'static str {
        match self {
            Group::Language => msg::language(),
            Group::Profile => msg::profile_group(),
            Group::Startup => msg::startup_group(),
            Group::InGame => msg::ingame_group(),
            Group::Program => msg::program_group(),
            Group::View => msg::view_group(),
            Group::Games => msg::games_group(),
            Group::Music => msg::music_group(),
            Group::Effects => msg::effects_group(),
            Group::Appearance => msg::appearance_group(),
            Group::Screen => msg::screen_group(),
            Group::Controller => msg::controller_group(),
            Group::Buttons => msg::buttons_group(),
        }
    }
}

/// Uma linha da folha de ajustes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// Pilula com o nome do grupo.
    Head(Group),
    Name,
    /// A grelha de avatares.
    Avatar,
    Set(Setting),
    Version,
    Reset,
    /// Repetir a configuracao inicial.
    Setup,
    /// Nome do controle ligado.
    Controller,
    /// Tabela de teclas e botoes.
    Table,
}

pub fn rows(section: Section) -> &'static [Row] {
    use Row::{Avatar, Controller, Head, Name, Reset, Set, Setup, Table, Version};
    use Setting as S;
    match section {
        Section::Geral => &[
            Head(Group::Language),
            Set(S::Language),
            Head(Group::Profile),
            Name,
            Avatar,
            Head(Group::Startup),
            Set(S::AutoStart),
            Set(S::StartAt),
            Set(S::ScanOnStart),
            Head(Group::InGame),
            Set(S::OnLaunch),
            Set(S::OnExit),
            Head(Group::Program),
            Set(S::CloseToTray),
            Set(S::ConfirmQuit),
            Set(S::Clock),
            Set(S::CheckUpdates),
            Setup,
            Version,
            Reset,
        ],
        Section::Biblioteca => &[
            Head(Group::View),
            Set(S::Layout),
            Set(S::Order),
            Head(Group::Games),
            Set(S::Join),
            Set(S::Preferred),
            Set(S::Hidden),
        ],
        Section::Som => &[
            Head(Group::Music),
            Set(S::Music),
            Set(S::MusicVolume),
            Set(S::Background),
            Head(Group::Effects),
            Set(S::Sfx),
            Set(S::SfxVolume),
        ],
        Section::Visual => &[
            Head(Group::Appearance),
            Set(S::Mode),
            Set(S::Tint),
            Set(S::Rotate),
            Set(S::Animation),
            Head(Group::Screen),
            Set(S::Bar),
            Set(S::Scale),
            Set(S::Fullscreen),
            Set(S::FullscreenStart),
        ],
        Section::Controles => &[
            Head(Group::Controller),
            Controller,
            Set(S::Buttons),
            Set(S::ConfirmWith),
            Set(S::Sensitivity),
            Set(S::Repeat),
            Head(Group::Buttons),
            Table,
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn from(map: &HashMap<&str, String>) -> Settings {
        Settings::load(|k| map.get(k).cloned())
    }

    #[test]
    fn closing_to_the_tray_is_on_until_turned_off() {
        let mut map = HashMap::new();
        assert!(from(&map).close_to_tray);
        let mut s = Settings::default();
        s.step(Setting::CloseToTray, 1, true, &[]);
        assert!(!s.close_to_tray);
        map.extend(s.entries());
        assert_eq!(map["close_to_tray"], "0");
        assert!(!from(&map).close_to_tray);
        assert!(s.reset().close_to_tray);
        let geral = rows(Section::Geral);
        let at = |x| geral.iter().position(|&r| r == Row::Set(x));
        assert_eq!(
            at(Setting::CloseToTray).map(|i| i + 1),
            at(Setting::ConfirmQuit)
        );
    }

    #[test]
    fn the_title_bar_choice_is_kept_and_survives_nothing_else() {
        assert_eq!(Settings::default().bar, Bar::Orbe);
        let mut s = Settings::default();
        s.step(Setting::Bar, 1, true, &[]);
        assert_eq!(s.bar, Bar::Windows);
        let kept: HashMap<&str, String> = s.entries().into_iter().collect();
        assert_eq!(from(&kept).bar, Bar::Windows);
        // "Restaurar padrao" volta a barra do Orbe.
        assert_eq!(s.reset().bar, Bar::Orbe);
    }

    #[test]
    fn empty_store_gives_defaults() {
        let s = from(&HashMap::new());
        assert_eq!(s, Settings::default());
        assert_eq!(s.start, StartAt::Login);
        assert_eq!(s.on_launch, OnLaunch::Minimize);
        assert_eq!(s.on_exit, OnExit::Return);
        assert!(s.confirm_quit && s.join && s.rotate && s.scan_on_start);
        assert!(!s.show_hidden && !s.fullscreen_start);
        assert_eq!(
            (s.mode, s.tint, s.sensitivity),
            (Mode::Light, Tint::Steel, 45)
        );
        assert_eq!((s.scale, s.music_volume, s.sfx_volume), (100, 60, 70));
    }

    #[test]
    fn everything_round_trips() {
        let mut s = Settings::default();
        let all = Section::ALL.into_iter().flat_map(rows);
        for row in all {
            if let Row::Set(setting) = row {
                s.step(*setting, -1, true, &LauncherId::ALL);
            }
        }
        assert_ne!(s, Settings::default());
        let map: HashMap<&str, String> = s.entries().into_iter().collect();
        assert_eq!(from(&map), s);
    }

    #[test]
    fn corrupt_values_fall_back() {
        let map: HashMap<&str, String> = Settings::default()
            .entries()
            .into_iter()
            .map(|(k, _)| (k, "??".to_string()))
            .collect();
        assert_eq!(from(&map), Settings::default());
        let map = HashMap::from([
            ("scale", "93".to_string()),
            ("pad_stick", "200".to_string()),
            ("music_volume", "900".to_string()),
            ("name", "  ".to_string()),
        ]);
        assert_eq!(from(&map), Settings::default());
    }

    #[test]
    fn keys_from_the_first_version_still_work() {
        let map = HashMap::from([
            ("name", "Ana".to_string()),
            ("music", "0".to_string()),
            ("music_volume", "30".to_string()),
            ("grid", "1".to_string()),
            ("sort", "horas".to_string()),
            ("animation", "1".to_string()),
            ("fullscreen", "1".to_string()),
        ]);
        let s = from(&map);
        assert_eq!(s.name, "Ana");
        assert!(!s.music && s.grid && s.fullscreen_start);
        assert_eq!((s.music_volume, s.sort), (30, SortBy::Hours));
        assert_eq!(s.animation, Motion::Auto);
        let off = HashMap::from([("animation", "0".to_string())]);
        assert_eq!(from(&off).animation, Motion::Off);
    }

    #[test]
    fn the_avatar_is_saved_checked_and_kept() {
        let of = |v: &str| {
            let map = HashMap::from([("avatar", v.to_string())]);
            from(&map).avatar
        };
        assert_eq!(Settings::default().avatar, Avatar::Peixe);
        for &a in Avatar::ALL {
            assert_eq!(of(a.id()), a);
            let s = Settings {
                avatar: a,
                ..Settings::default()
            };
            assert!(s.entries().contains(&("avatar", a.id().to_string())));
            assert_eq!(s.reset().avatar, a);
        }
        assert_eq!(of("dragao"), Avatar::Peixe);
        assert_eq!(Avatar::ALL.len(), 11);
    }

    #[test]
    fn reset_keeps_only_the_name() {
        let s = Settings {
            name: "Ana".into(),
            scale: 150,
            tint: Tint::Abyss,
            music: false,
            ..Settings::default()
        };
        let r = s.reset();
        assert_eq!(r.name, "Ana");
        assert_eq!(
            Settings {
                name: DEFAULT_NAME.into(),
                ..r
            },
            Settings::default()
        );
    }

    #[test]
    fn numbers_clamp_and_can_wrap() {
        let mut s = Settings::default();
        for _ in 0..20 {
            s.step(Setting::Scale, 1, false, &[]);
        }
        assert_eq!(s.scale, 150);
        s.step(Setting::Scale, 1, true, &[]);
        assert_eq!(s.scale, 80);
        s.step(Setting::Scale, -1, false, &[]);
        assert_eq!(s.scale, 80);
        s.music_volume = 100;
        s.step(Setting::MusicVolume, 1, false, &[]);
        assert_eq!(s.music_volume, 100);
        s.step(Setting::MusicVolume, 1, true, &[]);
        assert_eq!(s.music_volume, 0);
    }

    #[test]
    fn old_stick_levels_and_scales_still_load() {
        for (id, value) in [("baixa", 25), ("media", 45), ("alta", 65), ("55", 55)] {
            let s = from(&HashMap::from([("pad_stick", id.to_string())]));
            assert_eq!(s.sensitivity, value);
            let back: HashMap<&str, String> = s.entries().into_iter().collect();
            assert_eq!(back["pad_stick"], id);
        }
        for scale in [80, 90, 100, 110, 125, 150] {
            let s = from(&HashMap::from([("scale", scale.to_string())]));
            assert_eq!(s.scale, scale);
        }
    }

    #[test]
    fn themes_and_modes_parse_and_keep_old_ids() {
        for (id, tint) in [
            ("aco", Tint::Steel),
            ("nevoa", Tint::Mist),
            ("abismo", Tint::Abyss),
            ("aurora", Tint::Aurora),
            ("lagoa", Tint::Lagoon),
            ("ametista", Tint::Amethyst),
            ("grafite", Tint::Graphite),
            ("crepusculo", Tint::Dusk),
        ] {
            let s = from(&HashMap::from([("tint", id.to_string())]));
            assert_eq!(s.tint, tint);
            assert_eq!(s.mode, Mode::Light);
        }
        assert_eq!(Tint::ALL.len(), 8);
        for (id, mode) in [
            ("claro", Mode::Light),
            ("escuro", Mode::Dark),
            ("auto", Mode::Auto),
        ] {
            assert_eq!(from(&HashMap::from([("mode", id.to_string())])).mode, mode);
        }
    }

    #[test]
    fn preferred_launcher_cycles_through_the_installed_ones() {
        let mut s = Settings::default();
        let found = [LauncherId::Steam, LauncherId::Xbox];
        let mut seen = Vec::new();
        for _ in 0..3 {
            s.step(Setting::Preferred, 1, true, &found);
            seen.push(s.preferred);
        }
        assert_eq!(
            seen,
            [Some(LauncherId::Steam), Some(LauncherId::Xbox), None]
        );
    }
}

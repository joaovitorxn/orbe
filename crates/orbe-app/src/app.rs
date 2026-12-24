//! Estado da aplicacao e o que cada acao faz.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui::{AppContext as _, Context, FocusHandle, Task, Window};
use orbe_core::{
    AddedGame, Game, LaunchTarget, LauncherId, LauncherInfo, Library, Phrase, SessionEvent,
};

use crate::action::{Action, Field, Hub, Section, View};
use crate::audio::{Audio, Scene, Sfx, Sound};
use crate::autostart::{self, Autostart};
use crate::commands::{self, Cmd, Ctx};
use crate::data::{Persist, Source, now_unix};
use crate::form::{self, Cover, FormError, GameForm, Pick, Picker};
use crate::fx;
use crate::geom::Rect;
use crate::i18n::{self, Choice, Lang, strings as msg};
use crate::images::Images;
use crate::input::{Input, Mode, Moved};
use crate::intro::{self, Intro};
use crate::library::{self, Entry, Filter};
use crate::nav::{self, Dir, Item, Kind};
use crate::oscursor;
use crate::osk::{self, Key, Osk};
use crate::pad::{self, PadEvent, PadInfo, PadMsg};
use crate::screens::panels::{TAB_STEP, TABS_SCROLL};
use crate::settings::{
    Avatar, Bar, DEFAULT_NAME, Mode as ColorMode, Motion, OnExit, OnLaunch, Setting, Settings,
    StartAt, Tint,
};
use crate::setup::{self, Setup, Step};
use crate::slider::{self, Accel, Grab};
use crate::sys::{self, Local};
use crate::theme::{self, Theme};
use crate::times::FrameTimes;
use crate::titlebar;
use crate::tray;
use crate::ui::{Hit, Layer};
use crate::update::Updates;
use crate::volume::{self, Arrow, Channel};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Login,
    /// A configuracao inicial.
    Setup,
    Main,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dialog {
    Details(String),
    Search {
        previous: String,
        filter: Filter,
        /// O ecra de onde se abriu, para onde "Cancelar" volta.
        from: View,
    },
    Name,
    Quit,
    StopSession,
    Message(String),
    Notices,
    /// "Restaurar padrao?"
    Reset,
    /// Juntar um jogo, ou alterar um que se juntou (o seu identificador).
    GameForm {
        editing: Option<String>,
    },
    /// Um nome novo para um jogo (a sua chave).
    Rename(String),
    /// "Remover do Orbe?"
    RemoveGame(String),
    /// O ficheiro de um jogo juntado ja la nao esta.
    MissingGame(String),
    /// A versao nova: instalar agora ou depois.
    Update,
    /// Nao se pode escrever na pasta do programa: atualizar a mao.
    UpdateByHand,
}

impl Dialog {
    pub fn has_input(&self) -> bool {
        matches!(
            self,
            Dialog::Search { .. } | Dialog::Name | Dialog::Rename(_)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BandKind {
    Login,
    Rescan,
    Launch,
    /// A procura da configuracao inicial.
    Setup,
    /// A descarregar uma versao nova.
    Download,
    /// A trocar o programa; ja nao se cancela.
    Install,
}

pub struct Band {
    pub kind: BandKind,
    pub started: Instant,
    pub min: Duration,
    pub messages: Vec<String>,
    opener: String,
}

impl Band {
    /// O alvo que tinha o foco quando a faixa abriu.
    pub fn opener(&self) -> &str {
        &self.opener
    }
}

pub struct Playing {
    pub key: String,
    pub name: String,
    game: Game,
    events: Receiver<SessionEvent>,
    /// (inicio unix, instante) depois de o jogo ser detetado.
    pub started: Option<(i64, Instant)>,
    /// A janela "Em jogo" ja esta a frente (depois da faixa).
    pub shown: bool,
    opener: String,
}

/// O que fazer a janela por causa de um jogo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowDo {
    Minimize,
    Restore,
}

#[derive(Default)]
pub struct Anim {
    pub view: Option<Instant>,
    pub ghost: Option<(Vec<Layer>, Instant)>,
    pub title: Option<(View, Instant)>,
    pub dialog: Option<Instant>,
    pub login_intro: Option<Instant>,
    pub home_intro: Option<Instant>,
    pub leave_login: Option<(Vec<Layer>, Instant)>,
    pub band_close: Option<Instant>,
    pub hero: Option<(String, Instant)>,
    /// A seccao de onde se vem, enquanto o seletor alarga a nova.
    pub hub: Option<(Hub, Instant)>,
    /// Para que lado entra o ecra novo (0: de baixo).
    pub dir: f32,
}

/// Um aviso da faixa do Inicio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Quem e e o que diz: dispensado, so volta se isto mudar.
    pub id: String,
    pub launcher: Option<LauncherId>,
    pub text: String,
}

/// O aviso de que se esta a procurar; dispensa-lo vale so para essa procura.
const SCANNING: &str = "scan";
const DISMISSED: &str = "dismissed";
/// O principio do aviso de uma versao nova; a seguir vai a versao.
pub const UPDATE: &str = "update:";
/// A faixa fecha-se (ou abre-se) neste tempo.
const STRIP_TIME: f32 = crate::tokens::T_FAST;

/// Duracao da passagem de um tema para outro.
pub const FADE: f32 = crate::tokens::T_MID;
/// Depois da ultima volta da roda, a escala pedida aplica-se.
const WHEEL_SETTLE: Duration = Duration::from_millis(450);

/// A marca do comando: desliza de um item para o outro.
pub struct Marker {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub since: Instant,
    pub visible: bool,
}

pub struct App {
    pub source: Source,
    pub persist: Persist,
    pub audio: Audio,
    pub images: Images,
    pub update: Updates,
    pub screen: Screen,
    pub view: View,
    pub section: Section,
    pub launcher_detail: Option<LauncherId>,

    /// Os jogos dos launchers e os juntados a mao.
    games: Vec<Game>,
    /// So os que a procura encontrou.
    pub(crate) found: Vec<Game>,
    pub added: Vec<AddedGame>,
    /// Os nomes que o utilizador mudou, por jogo.
    renames: HashMap<String, String>,
    /// A pasta das capas escolhidas, ao lado da base de dados.
    pub covers: PathBuf,
    /// Os avisos dispensados.
    dismissed: Vec<String>,
    /// A faixa dos avisos esta aberta, e desde quando mudou.
    strip_shown: bool,
    strip_since: Option<Instant>,
    /// A janela de juntar um jogo, enquanto aberta.
    pub form: Option<GameForm>,
    /// A janela por baixo da atual, para onde se volta, e o seu foco.
    under: Option<(Dialog, String)>,
    pub picker: Picker,
    /// Ha uma janela do Windows aberta a espera de resposta.
    picking: bool,
    pub launchers: Vec<LauncherInfo>,
    pub entries: Vec<Entry>,
    pub scanned: bool,
    pub scanning: bool,
    /// (launchers, jogos) da ultima leitura, mostrados na entrada.
    pub last_counts: Option<(usize, usize)>,

    pub filter: Filter,
    pub query: String,
    pub scroll: f32,
    /// A rolagem como esta desenhada, e onde pode parar.
    pub scroll_drawn: f32,
    pub scroll_stops: Vec<f32>,
    pub scroll_max: f32,
    /// Rolagem das abas; `None` deixa a escolhida a vista.
    pub tab_scroll: Option<f32>,
    pub tab_view: Option<(Rect, f32, f32)>,
    pub recent_page: i32,
    pub hero: Option<String>,
    pub tick: usize,

    pub focus: String,
    pub hits: Vec<Hit>,
    pub default_key: Option<String>,
    pub dialog: Option<Dialog>,
    pub setup: Option<Setup>,
    /// As animacoes da configuracao inicial.
    pub intro: Intro,
    /// Atraso por launcher na procura de demonstracao (so em testes).
    pub slow_scan: u64,
    pub osk: Option<Osk>,
    /// A seccao do ultimo quadro.
    pub last_hub: Hub,
    /// Chegou-se a busca a percorrer as seccoes: o campo espera.
    pub search_idle: bool,
    openers: Option<String>,
    pub band: Option<Band>,
    pub playing: Option<Playing>,
    pub input: String,
    /// Ao abrir um campo, o primeiro caracter substitui o texto.
    pub input_selected: bool,
    /// O que o metodo de escrita (IME) ainda esta a compor, a seguir ao texto.
    pub marked: Option<String>,
    /// Onde esta o cursor do campo, em pixeis logicos da janela (para o IME).
    pub caret: Option<Rect>,
    pub toast: Option<(String, Instant)>,
    pub flash: Option<(String, Action, Instant)>,

    pub settings: Settings,
    pub anim: Anim,
    pub marker: Marker,
    /// Rato, comando ou teclado.
    pub input_mode: Input,
    pub view_layers: Vec<Layer>,
    pub mist: Mist,
    pub started: Instant,
    /// Tempo da animacao de fundo (para quando ela para).
    pub clock: f32,
    last_step: Instant,
    pub now: Local,
    pub active: bool,
    pub visible: bool,
    pub system_motion: bool,
    last_hero: Instant,
    last_news: Instant,
    last_move_sound: Instant,
    pub pointer: (f32, f32),
    pub focus_handle: Option<FocusHandle>,
    heartbeat: Option<Task<()>>,
    /// Entrada roteirizada: trata a janela como ativa mesmo sem o foco.
    pub forced_active: bool,
    shown_second: Option<u64>,
    pub frame_times: FrameTimes,
    /// O controle usado mais recentemente.
    pub controller: Option<PadInfo>,
    pub pad_config: pad::Shared,
    registry: Box<dyn Autostart>,
    /// O valor lido do registo.
    pub autostart_on: bool,
    pub fullscreen_now: bool,
    window_do: Option<WindowDo>,
    /// Abrir em tela cheia, adiado enquanto a janela esta minimizada.
    pending_fullscreen: bool,
    /// A area mudou: rolar ate ao foco no proximo quadro.
    pub reveal_pending: bool,
    pub area: (f32, f32),
    /// O deslizante preso ao rato.
    drag: Option<(Setting, Grab)>,
    /// O canal cujo botao (ou deslizante) tem o rato em cima.
    vol_hover: Option<Channel>,
    /// Deslizante de som preso ao rato, e a sua calha.
    vol_drag: Option<(Channel, Rect)>,
    /// O ultimo volume audivel de cada canal, para voltar de zero.
    vol_remembered: [u8; 2],
    /// De onde o foco veio, com teclado ou controle, para os botoes de som.
    vol_return: String,
    /// Chegou-se de cima ou de baixo: uma tecla ainda presa nao mexe no volume.
    vol_held: Option<Instant>,
    /// O deslizante desenhado: canal, zona em que o rato o segura, calha.
    pub popover: Option<(Channel, Rect, Rect)>,
    /// Escala pedida pela roda, ainda por aplicar.
    pub(crate) pending_scale: Option<(u8, Instant)>,
    accel: Accel,
    wheel_rest: f32,
    scrolled_at: Option<Instant>,
    /// Os programas do Windows estao no escuro.
    pub system_dark: bool,
    /// O tema de onde se vem, durante a passagem.
    pub fade: Option<(Theme, Instant)>,
    /// O que se disse por ultimo a barra de titulo do Windows.
    pub title_dark: Option<(bool, Option<u32>)>,
    /// A nossa janela, para o cursor.
    pub hwnd: Option<isize>,
    /// As dicas clicaveis do ultimo quadro.
    pub bar: Vec<(Rect, Cmd)>,
    /// O anel de um clique ou de um confirmar: centro (unidades) e inicio.
    pub ripple: Option<(f32, f32, Instant)>,
    /// A marca a avancar (confirmar) ou a recuar (voltar).
    pub push: Option<(bool, Instant)>,
}

#[derive(Default)]
pub struct Mist {
    pub image: Option<std::sync::Arc<gpui::RenderImage>>,
    pub at: f32,
    pub size: (u32, u32),
    pub serial: u64,
    pub color: Option<gpui::Rgba>,
}

/// O que a faixa diz enquanto se procura de novo: os launchers ja conhecidos.
fn rescan_messages(known: &[LauncherId]) -> Vec<String> {
    let mut out: Vec<String> = known
        .iter()
        .filter(|&&id| id != LauncherId::Added)
        .take(3)
        .map(|&id| msg::reading_library(i18n::launcher(id, Phrase::Of)))
        .collect();
    if out.is_empty() {
        out = vec![msg::finding_launchers().into()];
    }
    out
}

/// O alvo de cada escolha de fechar, na configuracao inicial.
pub fn closing_key(tray: bool) -> &'static str {
    if tray { "cl:tray" } else { "cl:quit" }
}

pub fn launcher_key(id: LauncherId) -> &'static str {
    id.key()
}

impl App {
    pub fn new(
        source: Source,
        persist: Persist,
        muted: bool,
        registry: Box<dyn Autostart>,
        cx: &mut Context<Self>,
    ) -> App {
        App::assemble(source, persist, muted, registry, Some(cx.focus_handle()))
    }

    /// Sem `focus_handle` nao ha janela: e assim que os testes montam os ecras.
    pub(crate) fn assemble(
        source: Source,
        persist: Persist,
        muted: bool,
        registry: Box<dyn Autostart>,
        focus_handle: Option<FocusHandle>,
    ) -> App {
        let settings = Settings::load(|key| persist.setting(key));
        i18n::set_lang(settings.language.resolve(i18n::system()));
        let last_counts = persist.setting("last_counts").and_then(|v| {
            let (a, b) = v.split_once(' ')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        });
        let first = setup::needed(&persist);
        let now = Instant::now();
        let vol_remembered = Channel::ALL.map(|c| match c.volume(&settings) {
            0 => c.volume(&Settings::default()),
            v => v,
        });
        let mut app = App {
            source,
            audio: Audio::start(muted),
            images: Images::default(),
            update: Updates::default(),
            screen: Screen::Login,
            view: View::Inicio,
            section: Section::Geral,
            launcher_detail: None,
            games: Vec::new(),
            found: Vec::new(),
            added: persist.added_games(),
            renames: persist.names(),
            covers: std::env::temp_dir().join("orbe-demo-covers"),
            dismissed: persist
                .setting(DISMISSED)
                .map(|v| v.lines().map(String::from).collect())
                .unwrap_or_default(),
            strip_shown: true,
            strip_since: None,
            form: None,
            under: None,
            picker: Picker::default(),
            picking: false,
            launchers: Vec::new(),
            entries: Vec::new(),
            scanned: false,
            scanning: false,
            last_counts,
            filter: Filter::All,
            query: String::new(),
            scroll: 0.0,
            scroll_drawn: 0.0,
            scroll_stops: Vec::new(),
            scroll_max: 0.0,
            tab_scroll: None,
            tab_view: None,
            recent_page: 0,
            hero: None,
            tick: 0,
            focus: "lg:entrar".into(),
            hits: Vec::new(),
            default_key: None,
            dialog: None,
            setup: None,
            intro: Intro::default(),
            slow_scan: 0,
            osk: None,
            last_hub: Hub::Home,
            search_idle: false,
            openers: None,
            band: None,
            playing: None,
            input: String::new(),
            input_selected: false,
            marked: None,
            caret: None,
            toast: None,
            flash: None,
            settings,
            anim: Anim::default(),
            input_mode: Input::new(Mode::Keyboard, None),
            marker: Marker {
                from: (0.0, 0.0),
                to: (0.0, 0.0),
                since: now,
                visible: false,
            },
            view_layers: Vec::new(),
            mist: Mist::default(),
            started: now,
            clock: 1.3,
            last_step: now,
            now: sys::local_now(),
            active: true,
            visible: true,
            system_motion: sys::animations_enabled(),
            last_hero: now,
            last_news: now,
            last_move_sound: now,
            pointer: (-1.0, -1.0),
            focus_handle,
            heartbeat: None,
            forced_active: false,
            shown_second: None,
            frame_times: FrameTimes::default(),
            persist,
            controller: None,
            pad_config: Arc::new(Mutex::new(pad::Config::default())),
            registry,
            autostart_on: false,
            fullscreen_now: false,
            window_do: None,
            pending_fullscreen: false,
            reveal_pending: false,
            area: (0.0, 0.0),
            drag: None,
            vol_hover: None,
            vol_drag: None,
            vol_remembered,
            vol_return: String::new(),
            vol_held: None,
            popover: None,
            pending_scale: None,
            accel: Accel::default(),
            wheel_rest: 0.0,
            scrolled_at: None,
            system_dark: false,
            fade: None,
            title_dark: None,
            hwnd: None,
            bar: Vec::new(),
            ripple: None,
            push: None,
        };
        app.refresh_autostart();
        app.apply_sound();
        app.audio.send(Sound::Scene(Scene::Login));
        app.anim.login_intro = app.motion().then_some(now);
        if first {
            app.screen = Screen::Setup;
            app.setup = Some(Setup::new(&app.settings, false));
            app.focus = format!("lang:{}", i18n::lang().tag());
            let motion = app.motion();
            app.intro.open(motion);
        } else if app.source.is_demo() {
            // A demonstracao le na hora, para a entrada ja ter numeros.
            let lib = app.cached_scan().unwrap_or_else(|| {
                let lib = app.source.scan();
                app.persist.save_scan(&lib);
                lib
            });
            app.apply_library(lib);
            app.scanned = false;
        }
        app
    }

    /* ---------- tema ---------- */

    pub fn target_theme(&self) -> Theme {
        Theme::resolve(self.settings.tint, self.settings.mode, self.system_dark)
    }

    /// O tema deste instante (a meio da passagem, se houver uma).
    pub fn theme(&self) -> Theme {
        let to = self.target_theme();
        match &self.fade {
            Some((from, at)) => {
                let t = (at.elapsed().as_secs_f32() / FADE).min(1.0);
                Theme::mix(*from, to, t)
            }
            None => to,
        }
    }

    pub fn is_dark(&self) -> bool {
        theme::is_dark(self.settings.mode, self.system_dark)
    }

    /// Chamado depois de algo que possa mudar o tema, com o que se via antes.
    fn retheme(&mut self, before: Theme) {
        if before != self.target_theme() {
            self.fade = self.motion().then(|| (before, Instant::now()));
        }
    }

    /// Poe em pratica o idioma dos ajustes (ou o do Windows), ja.
    pub fn apply_language(&mut self) {
        let lang = self.settings.language.resolve(i18n::system());
        if lang == i18n::lang() {
            return;
        }
        // O nome de fabrica escrito num campo acompanha o idioma.
        let player = msg::player();
        i18n::set_lang(lang);
        if self.input == player {
            self.input = msg::player().into();
        }
        if let Some(s) = self.setup.as_mut().filter(|s| s.name == player) {
            s.name = msg::player().into();
        }
    }

    /// Um idioma da lista da configuracao: vale logo, grava-se no fim.
    fn pick_language(&mut self, lang: Lang) {
        self.settings.language = Choice::picking(lang, i18n::system());
        self.apply_language();
        self.save_settings();
        self.sfx(Sfx::Toggle);
    }

    /// O Windows mudou o modo dos programas.
    pub fn set_system_dark(&mut self, dark: bool) {
        let before = self.theme();
        self.system_dark = dark;
        self.retheme(before);
    }

    pub fn motion(&self) -> bool {
        match self.settings.animation {
            Motion::Auto => self.system_motion,
            Motion::On => true,
            Motion::Off => false,
        }
    }

    /// Depois de a janela existir: arranque minimizado, tela cheia e tela inicial.
    pub fn start(
        &mut self,
        window: &mut Window,
        scripted: bool,
        minimized: bool,
        cx: &mut Context<Self>,
    ) {
        self.hwnd = sys::hwnd(window);
        if let Some(hwnd) = self.hwnd {
            oscursor::install(hwnd, scripted);
            titlebar::set_native(hwnd, self.settings.bar == Bar::Windows);
            let over = !scripted && !minimized && oscursor::pointer_over(hwnd);
            let mode = if over { Mode::Mouse } else { Mode::Keyboard };
            self.input_mode = Input::new(mode, oscursor::cursor_pos());
            self.apply_mode();
        }
        if minimized {
            if let Some(hwnd) = sys::hwnd(window) {
                sys::minimize(hwnd);
            }
            self.visible = false;
            self.pending_fullscreen = self.settings.fullscreen_start;
        } else if self.settings.fullscreen_start && !scripted {
            window.toggle_fullscreen();
        }
        if self.settings.start == StartAt::Home && self.setup.is_none() {
            self.load_games(cx);
            self.enter(View::Inicio, true);
        }
        self.sync_audio();
        self.sync_pad();
        self.start_updates(cx);
    }

    /// O foco ou a visibilidade da janela mudaram.
    pub fn window_changed(&mut self, window: &mut Window) {
        if !self.active && !self.forced_active {
            oscursor::release();
            self.release();
        }
        if self.pending_fullscreen && self.active && self.visible {
            self.pending_fullscreen = false;
            window.toggle_fullscreen();
        }
        // Ao perder o foco o cursor do Windows volta mesmo com o rato parado.
        if let Some(hwnd) = self.hwnd {
            oscursor::refresh(hwnd);
        }
        // O idioma do Windows pode ter mudado entretanto.
        self.apply_language();
        self.refresh_autostart();
        self.sync_audio();
        self.sync_pad();
    }

    fn refresh_autostart(&mut self) {
        self.autostart_on = self.registry.read().is_ok_and(|v| v.is_some());
    }

    fn sync_audio(&self) {
        let heard = self.settings.background_sound || self.active || self.forced_active;
        self.audio.send(Sound::Visible(self.visible && heard));
    }

    /// Ha um jogo a correr?
    fn game_running(&self) -> bool {
        self.playing.as_ref().is_some_and(|p| p.started.is_some())
    }

    /// Diz ao comando se a entrada e para nos, e como a ler.
    fn sync_pad(&self) {
        let blocked = !self.awake() || self.game_running();
        let mut config = pad::lock(&self.pad_config);
        config.apply(&self.settings);
        config.block(blocked, Instant::now());
    }

    pub fn awake(&self) -> bool {
        self.visible && (self.active || self.forced_active)
    }

    /// O fundo mexe-se?
    pub fn animating(&self) -> bool {
        self.awake() && self.motion() && !self.playing.as_ref().is_some_and(|p| p.shown)
    }

    pub fn advance_clock(&mut self) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_step).as_secs_f32().min(0.1);
        self.last_step = now;
        if self.animating() {
            self.clock += dt;
        }
    }

    pub fn apply_sound(&mut self) {
        self.audio.send(Sound::Config {
            music: self.settings.music,
            sfx: self.settings.sfx,
            music_volume: self.settings.music_volume,
            sfx_volume: self.settings.sfx_volume,
        });
    }

    pub fn sfx(&self, s: Sfx) {
        self.audio.send(Sound::Sfx(s));
    }

    /* ---------- biblioteca ---------- */

    pub fn apply_library(&mut self, lib: Library) {
        self.found = lib.games;
        self.launchers = lib.launchers;
        self.scanned = true;
        self.scanning = false;
        self.rebuild();
        let launchers = self
            .found_launchers()
            .iter()
            .filter(|&&l| l != LauncherId::Added)
            .count();
        self.last_counts = Some((launchers, self.entries.len()));
        self.persist.set_setting(
            "last_counts",
            &format!("{launchers} {}", self.entries.len()),
        );
    }

    pub fn rebuild(&mut self) {
        self.games = self.found.clone();
        let covers = &self.covers;
        self.games
            .extend(self.added.iter().map(|g| g.to_game(covers)));
        let stats = self.persist.all_stats();
        let persist = &self.persist;
        let saved = |key: &str| {
            let v = persist.setting(&format!("pref:{key}"))?;
            LauncherId::EVERY
                .into_iter()
                .find(|&l| launcher_key(l) == v)
        };
        if let Filter::Launcher(id) = self.filter
            && (!self.settings.shows(id) || id == LauncherId::Added && self.added.is_empty())
        {
            self.filter = Filter::All;
        }
        self.entries = library::merge(
            &library::visible(&self.games, |id| self.settings.shows(id)),
            &stats,
            &library::Merge {
                join: self.settings.join,
                saved: &saved,
                preferred: self.settings.preferred,
                renamed: &|id| self.renames.get(id).cloned(),
            },
        );
        if self
            .hero
            .as_ref()
            .is_none_or(|h| self.entry(h).is_none_or(|e| e.hidden))
        {
            self.hero = library::recent(&self.entries, 1)
                .first()
                .map(|&i| self.entries[i].key.clone());
        }
    }

    pub fn entry(&self, key: &str) -> Option<&Entry> {
        self.entries.iter().find(|e| e.key == key)
    }

    /// Os instalados que aparecem no Orbe.
    pub fn found_launchers(&self) -> Vec<LauncherId> {
        let mut v = self.installed_launchers();
        v.retain(|&id| self.settings.shows(id));
        v
    }

    /// Todos os que ha no PC, mesmo os escondidos (ver `library::present`).
    pub fn installed_launchers(&self) -> Vec<LauncherId> {
        library::present(&self.launchers, &self.games)
    }

    pub fn shown_games(&self) -> Vec<usize> {
        library::select(
            &self.entries,
            self.filter,
            self.settings.sort,
            &self.query,
            self.settings.show_hidden,
        )
    }

    /// Ha launchers no PC, mas estao todos escondidos.
    pub fn all_hidden(&self) -> bool {
        self.found_launchers().is_empty() && !self.installed_launchers().is_empty()
    }

    /// Todos os jogos encontrados, mesmo os de launchers escondidos.
    pub fn games(&self) -> &[Game] {
        &self.games
    }

    /// Os avisos verdadeiros deste momento, dispensados ou nao.
    fn every_notice(&self) -> Vec<Notice> {
        let mut out: Vec<Notice> = self.update_notice().into_iter().collect();
        if self.scanning {
            out.push(Notice {
                id: SCANNING.into(),
                launcher: None,
                text: msg::looking_games().into(),
            });
            return out;
        }
        for l in &self.launchers {
            if let Some(text) = i18n::problems(l.id, &l.problems)
                && self.settings.shows(l.id)
            {
                out.push(Notice {
                    id: format!("problem:{}:{:?}", l.id.key(), l.problems),
                    launcher: Some(l.id),
                    text,
                });
            }
        }
        // Os juntados a mao nao foram "encontrados".
        let n = self
            .entries
            .iter()
            .filter(|e| !e.hidden && e.launchers().any(|l| l != LauncherId::Added))
            .count();
        out.push(Notice {
            id: format!("found:{n}"),
            launcher: None,
            text: match n {
                0 => msg::no_games_found().into(),
                n => msg::games_found(n),
            },
        });
        out
    }

    /// Os avisos para a faixa e para a janela dos avisos.
    pub fn notices(&self) -> Vec<Notice> {
        let mut all = self.every_notice();
        all.retain(|n| !self.dismissed.contains(&n.id));
        all
    }

    /// O aviso que a faixa mostra agora.
    pub fn shown_notice(&self) -> Option<Notice> {
        let mut all = self.notices();
        let n = all.len().max(1);
        (!all.is_empty()).then(|| all.swap_remove(self.tick % n))
    }

    fn save_dismissed(&self) {
        let kept: Vec<&str> = self
            .dismissed
            .iter()
            .filter(|id| *id != SCANNING)
            .map(String::as_str)
            .collect();
        self.persist.set_setting(DISMISSED, &kept.join("\n"));
    }

    pub fn dismiss(&mut self, ids: Vec<String>) {
        if ids.is_empty() {
            return;
        }
        let row = self.focus.strip_prefix("ntx:").and_then(|i| i.parse().ok());
        self.dismissed.extend(ids);
        self.save_dismissed();
        self.sfx(Sfx::Toggle);
        let left = self.notices().len();
        if self.dialog == Some(Dialog::Notices) {
            if left == 0 {
                self.close_dialog();
            } else if let Some(row) = row {
                let row: usize = row;
                self.focus = format!("ntx:{}", row.min(left - 1));
            }
        }
        if left == 0 && (self.focus.starts_with("tk") || self.focus.is_empty()) {
            self.focus = "nav:biblioteca".into();
        }
    }

    /// O aviso que o comando "Dispensar" leva.
    fn focused_notice(&self) -> Option<String> {
        if let Some(Action::Dismiss(id)) = self.focused_hit().map(|h| &h.action) {
            return Some(id.clone());
        }
        if let Some(row) = self.focus.strip_prefix("ntx:") {
            let row: usize = row.parse().ok()?;
            return self.notices().get(row).map(|n| n.id.clone());
        }
        self.focus
            .starts_with("tk")
            .then(|| self.shown_notice().map(|n| n.id))
            .flatten()
    }

    /// Quanto da faixa dos avisos se ve (0 fechada, 1 aberta).
    pub fn strip_open(&mut self) -> f32 {
        let shown = !self.notices().is_empty();
        if shown != self.strip_shown {
            self.strip_shown = shown;
            let visible = self.screen == Screen::Main && self.view == View::Inicio;
            self.strip_since = (visible && self.motion()).then(Instant::now);
        }
        self.strip_amount()
    }

    pub fn strip_amount(&self) -> f32 {
        let t = self
            .strip_since
            .map_or(1.0, |at| (at.elapsed().as_secs_f32() / STRIP_TIME).min(1.0));
        let t = 1.0 - (1.0 - t).powi(3);
        if self.strip_shown { t } else { 1.0 - t }
    }

    pub fn strip_moving(&self) -> bool {
        self.strip_since
            .is_some_and(|at| at.elapsed().as_secs_f32() < STRIP_TIME)
    }

    pub fn start_scan(&mut self, cx: &mut Context<Self>) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        self.dismissed.retain(|id| id != SCANNING);
        let source = self.source;
        let task = cx.background_spawn(async move { source.scan() });
        cx.spawn(async move |this, cx| {
            let lib = task.await;
            let _ = this.update(cx, |app, cx| {
                app.persist.save_scan(&lib);
                app.apply_library(lib);
                // Um aviso que deixou de ser verdade, se voltar, e novo.
                let now: Vec<String> = app.every_notice().into_iter().map(|n| n.id).collect();
                // O da versao nova nao depende desta procura.
                app.dismissed
                    .retain(|id| id.starts_with(UPDATE) || now.contains(id));
                app.save_dismissed();
                app.tick_band(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// A ultima procura, quando se pediu para nao procurar ao abrir.
    fn cached_scan(&self) -> Option<Library> {
        (!self.settings.scan_on_start)
            .then(|| self.persist.load_scan())
            .flatten()
            .filter(library::complete)
    }

    /// Ao abrir: a procura guardada, ou uma nova. Devolve `true` se veio guardada.
    fn load_games(&mut self, cx: &mut Context<Self>) -> bool {
        match self.cached_scan() {
            Some(lib) => {
                self.apply_library(lib);
                true
            }
            None => {
                self.start_scan(cx);
                false
            }
        }
    }

    /* ---------- foco e navegacao ---------- */

    pub fn focused_hit(&self) -> Option<&Hit> {
        self.hits.iter().find(|h| h.key == self.focus)
    }

    #[cfg(any(debug_assertions, feature = "script"))]
    pub fn set_focus(&mut self, key: impl Into<String>) {
        self.focus = key.into();
    }

    /// Foco escolhido no proximo desenho.
    pub fn refocus(&mut self) {
        self.focus.clear();
    }

    fn move_sound(&mut self) {
        if self.last_move_sound.elapsed() > Duration::from_millis(45) {
            self.last_move_sound = Instant::now();
            self.sfx(Sfx::Move);
        }
    }

    /// O teclado volta ao programa.
    pub fn focus_window(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = &self.focus_handle {
            focus.focus(window, cx);
        }
    }

    pub fn reveal(&mut self) {
        let Some(h) = self.focused_hit() else { return };
        let Some((id, view)) = h.scroll else { return };
        let (top, bottom) = (h.r.y - h.lead, h.r.bottom());
        if id == TABS_SCROLL {
            let now = self.tab_view.map_or(0.0, |t| t.2);
            self.tab_scroll = Some(if top < view.y {
                now - (view.y - top)
            } else if bottom > view.bottom() + 0.5 {
                now + TAB_STEP
            } else {
                now
            });
            return;
        }
        // A conta parte do que esta desenhado, e acaba num principio de linha.
        let (by, down) = if top < view.y - 0.5 {
            (top - view.y, false)
        } else if bottom > view.bottom() + 0.5 {
            (bottom - view.bottom(), true)
        } else {
            return;
        };
        let mut at = crate::layout::stop(&self.scroll_stops, self.scroll_drawn + by, down);
        // A descer nunca se passa o principio do alvo (um bloco conta por um).
        let start = self.scroll_drawn + (top - view.y);
        if down && at > start + 0.5 {
            at = crate::layout::stop(&self.scroll_stops, start, false);
        }
        self.scroll = at.clamp(0.0, self.scroll_max);
    }

    pub fn move_focus(&mut self, dir: Dir) {
        // Quem desce uma lista ate ao fim nao cai no volume.
        let vertical = matches!(dir, Dir::Up | Dir::Down);
        let from_list = vertical && self.focused_hit().is_some_and(|h| h.scroll.is_some());
        let hits: Vec<&Hit> = self
            .hits
            .iter()
            .filter(|h| !from_list || Channel::from_key(&h.key).is_none())
            .collect();
        let items: Vec<Item> = hits
            .iter()
            .map(|h| Item {
                rect: h.r,
                kind: h.kind,
                selected: h.selected,
                scroll: h.scroll,
            })
            .collect();
        let next = match hits.iter().position(|h| h.key == self.focus) {
            Some(i) => nav::step(&items, i, dir),
            None => (!items.is_empty()).then_some(0),
        };
        if let Some(i) = next {
            let mut key = hits[i].key.clone();
            // Ao entrar na grelha, o foco vai para o avatar escolhido.
            if key.starts_with("av:") && !self.focus.starts_with("av:") {
                let chosen = self
                    .setup
                    .as_ref()
                    .map_or(self.settings.avatar, |s| s.avatar);
                key = format!("av:{}", chosen.id());
            }
            if key.starts_with("lang:") && !self.focus.starts_with("lang:") {
                key = format!("lang:{}", i18n::lang().tag());
            }
            if key.starts_with("th:") && !self.focus.starts_with("th:") {
                key = format!("th:{}", self.settings.tint.id());
            }
            if key.starts_with("md:") && !self.focus.starts_with("md:") {
                key = format!("md:{}", self.settings.mode.id());
            }
            if vertical && Channel::from_key(&key).is_some() {
                self.vol_held = Some(Instant::now());
            }
            self.goto(key);
        }
    }

    /// Muda o foco com o teclado ou o controle.
    fn goto(&mut self, key: String) {
        if Channel::from_key(&key).is_some() && Channel::from_key(&self.focus).is_none() {
            self.vol_return.clone_from(&self.focus);
        }
        self.focus = key;
        self.reveal();
        self.move_sound();
    }

    /// Dos botoes de som de volta ao ecra.
    fn leave_volume(&mut self) {
        let fits =
            |key: &str| Channel::from_key(key).is_none() && self.hits.iter().any(|h| h.key == key);
        let back = [Some(self.vol_return.as_str()), self.default_key.as_deref()]
            .into_iter()
            .flatten()
            .find(|k| fits(k))
            .map(str::to_string)
            .or_else(|| {
                let mut others = self.hits.iter().map(|h| &h.key);
                others.find(|k| fits(k)).cloned()
            });
        self.vol_return.clear();
        if let Some(key) = back {
            self.focus = key;
            self.reveal();
            self.move_sound();
        }
    }

    /// Uma direcao: nas linhas de ajuste, esquerda e direita mudam o valor.
    fn direction(&mut self, dir: Dir, window: &mut Window) {
        let d = match dir {
            Dir::Left => -1,
            Dir::Right => 1,
            _ => 0,
        };
        if let Some(channel) = Channel::from_key(&self.focus) {
            self.volume_arrow(channel, dir);
            return;
        }
        match self.focused_hit().map(|h| &h.action) {
            Some(&Action::Cycle(s)) if d != 0 => self.change(s, d, false, window),
            Some(&Action::Slide(s)) if d != 0 => {
                let steps = self.accel.press(s as u32, d, Instant::now());
                self.slide(s, i32::from(d) * steps);
            }
            _ => self.move_focus(dir),
        }
    }

    /* ---------- som ---------- */

    fn volume_arrow(&mut self, channel: Channel, dir: Dir) {
        match volume::arrow(channel, dir) {
            Arrow::Change(d) => {
                const HOLD: Duration = Duration::from_millis(250);
                if self.vol_held.is_some_and(|t| t.elapsed() < HOLD) {
                    self.vol_held = Some(Instant::now());
                    return;
                }
                self.vol_held = None;
                self.slide(channel.setting(), i32::from(d));
            }
            Arrow::To(other) => self.goto(other.key().to_string()),
            Arrow::Leave => self.leave_volume(),
        }
    }

    /// O deslizante a mostrar.
    pub fn volume_open(&self) -> Option<Channel> {
        if let Some((channel, _)) = self.vol_drag {
            return Some(channel);
        }
        match self.mode() {
            Mode::Mouse => self.vol_hover,
            Mode::Keyboard | Mode::Pad => Channel::from_key(&self.focus),
        }
    }

    /// O canal debaixo do rato: o botao ou o seu deslizante aberto.
    fn volume_at(&self, x: f32, y: f32) -> Option<Channel> {
        match self.popover {
            Some((channel, zone, _)) if zone.contains(x, y) => Some(channel),
            _ => self.hit_at(x, y).and_then(|h| Channel::from_key(&h.key)),
        }
    }

    fn remember_volume(&mut self, channel: Channel) {
        let volume = channel.volume(&self.settings);
        if volume > 0 {
            self.vol_remembered[channel.index()] = volume;
        }
    }

    fn sound_changed(&mut self) {
        self.save_settings();
        self.apply_sound();
        self.sync_audio();
    }

    /// O botao de um canal: calar, ou voltar a ouvir com o volume de antes.
    pub fn toggle_channel(&mut self, channel: Channel) {
        self.remember_volume(channel);
        let before = self.vol_remembered[channel.index()];
        channel.toggle(&mut self.settings, before);
        self.sound_changed();
        // Com os efeitos calados o motor de som nao o toca.
        self.sfx(Sfx::Toggle);
    }

    /* ---------- controles deslizantes ---------- */

    /// O valor a mostrar: o que se arrasta, ou o guardado.
    pub fn level(&self, setting: Setting) -> u8 {
        if let Some((s, grab)) = &self.drag
            && *s == setting
        {
            return grab.value;
        }
        match self.pending_scale {
            Some((v, _)) if setting == Setting::Scale => v,
            _ => self.settings.level(setting),
        }
    }

    /// Aplica um valor sem o gravar.
    pub(crate) fn apply_level(&mut self, setting: Setting, value: u8) {
        if setting == Setting::Scale {
            self.pending_scale = None;
            if self.settings.scale != value {
                self.reveal_pending = true;
            }
        }
        match Channel::of(setting) {
            Some(channel) => channel.set(&mut self.settings, value),
            None => self.settings.set_level(setting, value),
        }
        self.apply_sound();
        self.sync_pad();
    }

    /// Passos por teclado, comando ou roda: aplica e grava.
    fn slide(&mut self, setting: Setting, steps: i32) {
        let Some(range) = setting.range() else { return };
        let now = self.level(setting);
        let next = range.nudge(now, steps);
        let channel = Channel::of(setting);
        let muted = channel.is_some_and(|c| !c.audible(&self.settings));
        if next == now && !(muted && steps > 0) {
            return;
        }
        if let Some(c) = channel {
            self.remember_volume(c);
            if steps > 0 {
                c.unmute(&mut self.settings);
            }
        }
        self.apply_level(setting, next);
        self.save_settings();
        // Nos sons, o proprio toque e a amostra.
        self.sfx(if setting == Setting::SfxVolume {
            Sfx::Toggle
        } else {
            Sfx::Move
        });
    }

    /// O rato prendeu a calha em `x`.
    fn grab(&mut self, setting: Setting, track: Rect, x: f32) {
        let Some(range) = setting.range() else { return };
        let value = self.level(setting);
        self.pending_scale = None;
        self.drag = Some((
            setting,
            Grab {
                track,
                range,
                value,
            },
        ));
        self.drag_to(x, track.cy());
    }

    pub fn dragging(&self) -> bool {
        self.drag.is_some() || self.vol_drag.is_some()
    }

    /// A escala so muda ao largar, para nada fugir debaixo do rato; o resto ja.
    pub fn drag_to(&mut self, x: f32, y: f32) -> bool {
        if let Some((channel, track)) = self.vol_drag {
            let value = slider::VOLUME.at_vertical(y, track);
            if value == channel.volume(&self.settings) {
                return false;
            }
            self.apply_level(channel.setting(), value);
            return true;
        }
        let Some((setting, grab)) = &mut self.drag else {
            return false;
        };
        if !grab.to(x) {
            return false;
        }
        let (setting, value) = (*setting, grab.value);
        if setting != Setting::Scale {
            self.apply_level(setting, value);
        }
        true
    }

    pub fn release(&mut self) -> bool {
        if let Some((channel, _)) = self.vol_drag.take() {
            self.remember_volume(channel);
            self.sound_changed();
            // Nos efeitos, um toque de amostra.
            if channel == Channel::Sfx && channel.audible(&self.settings) {
                self.sfx(Sfx::Toggle);
            }
            return true;
        }
        let Some((setting, grab)) = self.drag.take() else {
            return false;
        };
        self.apply_level(setting, grab.value);
        self.save_settings();
        if setting == Setting::SfxVolume {
            self.sfx(Sfx::Select);
        }
        true
    }

    fn cycle_focus(&mut self, back: bool) {
        let n = self.hits.len();
        if n == 0 {
            return;
        }
        let i = match self.hits.iter().position(|h| h.key == self.focus) {
            Some(i) if back => (i + n - 1) % n,
            Some(i) => (i + 1) % n,
            None => 0,
        };
        self.vol_held = None;
        self.goto(self.hits[i].key.clone());
    }

    fn hit_at(&self, x: f32, y: f32) -> Option<&Hit> {
        self.hits
            .iter()
            .rev()
            .find(|h| h.r.contains(x, y) && h.scroll.is_none_or(|(_, v)| v.contains(x, y)))
    }

    /* ---------- quem manda ---------- */

    pub fn mode(&self) -> Mode {
        self.input_mode.mode
    }

    fn apply_mode(&mut self) {
        oscursor::set_hidden(self.mode() != Mode::Mouse);
        if let Some(hwnd) = self.hwnd {
            oscursor::refresh(hwnd);
        }
    }

    /// Uma tecla, o comando ou um botao do rato. Devolve `true` se o modo mudou.
    pub fn used(&mut self, mode: Mode) -> bool {
        let changed = self.input_mode.used(mode, oscursor::cursor_pos());
        if changed {
            self.apply_mode();
        }
        changed
    }

    /// O rato esta em `at` (pixeis do ecra). So um movimento verdadeiro conta.
    pub fn mouse_moved(&mut self, at: (i32, i32)) -> Moved {
        let moved = self.input_mode.moved(at);
        if moved == Moved::Switch {
            // O proximo `hover` tem de apanhar o que esta debaixo do rato.
            self.pointer = (-1.0, -1.0);
            self.apply_mode();
        }
        moved
    }

    pub fn hover(&mut self, x: f32, y: f32) -> bool {
        if self.dragging() {
            return false;
        }
        // Conteudo que muda sob o rato parado nao rouba o foco.
        if (x - self.pointer.0).abs() < 0.5 && (y - self.pointer.1).abs() < 0.5 {
            return false;
        }
        let was = self.over_bar(self.pointer.0, self.pointer.1);
        self.pointer = (x, y);
        // O deslizante de som abre e fecha com o rato, e tapa o que esta por baixo.
        let sound = self.volume_at(x, y);
        let moved = sound != self.vol_hover;
        self.vol_hover = sound;
        if let Some(channel) = sound {
            self.vol_return.clear();
            if self.focus != channel.key() {
                self.focus = channel.key().to_string();
                self.move_sound();
                return true;
            }
            return moved;
        }
        // Sobre a barra o foco fica onde esta: as dicas falam dele.
        let over = self.over_bar(x, y);
        if over.is_some() || was.is_some() {
            if over != was {
                return true;
            }
            if over.is_some() {
                return false;
            }
        }
        match self.hit_at(x, y).map(|h| h.key.clone()) {
            Some(key) if key != self.focus => {
                self.focus = key;
                self.move_sound();
                true
            }
            _ => moved,
        }
    }

    /// O rato saiu da janela: o deslizante fecha.
    fn pointer_left(&mut self) -> bool {
        self.vol_drag.is_none() && self.vol_hover.take().is_some()
    }

    pub fn click(&mut self, x: f32, y: f32, window: &mut Window, cx: &mut Context<Self>) {
        self.settle();
        self.used(Mode::Mouse);
        oscursor::press();
        if self.motion() {
            self.ripple = Some((x, y, Instant::now()));
        }
        if let Some((channel, zone, track)) = self.popover
            && zone.contains(x, y)
        {
            self.focus = channel.key().to_string();
            self.vol_hover = Some(channel);
            if track.inset(-9.0).contains(x, y) {
                self.remember_volume(channel);
                self.vol_drag = Some((channel, track));
                self.drag_to(x, y);
            }
            return;
        }
        if let Some((i, cmd)) = self.over_bar(x, y) {
            let r = self.bar[i].0;
            self.command(cmd, x >= r.cx(), window, cx);
            return;
        }
        let hit = self.hit_at(x, y).map(|h| h.key.clone());
        let sound = hit.as_deref().and_then(Channel::from_key);
        if sound.is_some() {
            self.vol_hover = sound;
        }
        if self.band.is_some() && sound.is_none() && hit.as_deref() != Some("bcancel") {
            self.skip_band(cx);
            return;
        }
        if let Some(key) = hit {
            self.focus = key;
            let Some(hit) = self.focused_hit() else {
                return;
            };
            // Uma calha: comeca a arrastar.
            if let (Action::Slide(s), Some(track)) = (&hit.action, hit.track)
                && track.inset(-9.0).contains(x, y)
            {
                let s = *s;
                self.grab(s, track, x);
                return;
            }
            if let Some(pick) = hit.picks.iter().find(|p| p.0.contains(x, y)) {
                let action = pick.1.clone();
                self.run(action, window, cx);
                return;
            }
            // Nas bolas de um ajuste, a metade de cima sobe e a de baixo desce.
            let spin = match (&hit.action, hit.spin) {
                (Action::Cycle(s), Some(r)) if r.contains(x, y) => {
                    Some((*s, if y < r.cy() { 1 } else { -1 }))
                }
                _ => None,
            };
            match spin {
                Some((s, d)) => self.change(s, d, false, window),
                None => self.activate(window, cx),
            }
        }
    }

    fn over_bar(&self, x: f32, y: f32) -> Option<(usize, Cmd)> {
        self.bar
            .iter()
            .enumerate()
            .find(|(_, b)| b.0.contains(x, y))
            .map(|(i, b)| (i, b.1))
    }

    /// Ha algo clicavel debaixo do rato? (Realce do cursor.)
    pub fn over_clickable(&self) -> bool {
        let (x, y) = self.pointer;
        self.over_bar(x, y).is_some()
            || self.popover.is_some_and(|p| p.1.contains(x, y))
            || self
                .hit_at(x, y)
                .is_some_and(|h| !h.disabled && h.action != Action::None)
    }

    /// O clique numa dica faz o que o botao faria; `second`: a metade direita.
    fn command(&mut self, cmd: Cmd, second: bool, window: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            Cmd::Confirm => self.confirm_key(window, cx),
            Cmd::Back => {
                if self.osk.is_some() {
                    self.cancel_osk();
                } else if self.with_ctx(commands::back) == commands::Back::ClearField {
                    self.edit_text(|t, selected, _| {
                        t.clear();
                        *selected = false;
                    });
                } else {
                    self.back();
                }
            }
            Cmd::Details | Cmd::Dismiss => self.details_key(),
            Cmd::Search => self.search_key(),
            Cmd::Section => self.section_step(if second { 1 } else { -1 }),
            Cmd::Change => {
                // No som as setas mostradas sao para cima e para baixo.
                let dir = match (Channel::from_key(&self.focus).is_some(), second) {
                    (false, true) => Dir::Right,
                    (false, false) => Dir::Left,
                    (true, false) => Dir::Up,
                    (true, true) => Dir::Down,
                };
                self.direction(dir, window);
            }
            Cmd::Tab => self.tab_step(if second { 1 } else { -1 }),
            Cmd::Erase => self.erase(),
            Cmd::Space => self.type_text(" "),
            Cmd::Ok => self.start_button(cx),
        }
    }

    /// Mostram-se teclas: no teclado, e com o rato sem controle ligado.
    pub fn shows_keys(&self) -> bool {
        match self.mode() {
            Mode::Pad => false,
            Mode::Keyboard => true,
            Mode::Mouse => self.controller.is_none(),
        }
    }

    /// O retrato para `commands`, com o alvo dado.
    pub fn ctx<'a>(&'a self, target: Option<&'a Hit>, focus: &'a str) -> Ctx<'a> {
        Ctx {
            login: self.screen == Screen::Login
                || self.screen == Screen::Setup && self.setup.is_none(),
            hub: self.hub(),
            setup: self.setup.as_ref().map(|s| (s.step, s.replay)),
            osk: self.osk.is_some(),
            pad: self.mode() == Mode::Pad,
            view: self.view,
            launcher_detail: self.launcher_detail.is_some(),
            dialog: self.dialog.as_ref(),
            // A entrada que se segue a configuracao: confirmar passa-a, como na procura.
            band: self.band.as_ref().map(|b| match b.kind {
                BandKind::Login if self.intro.entering => &BandKind::Setup,
                _ => &b.kind,
            }),
            playing: self.playing.is_some(),
            playing_shown: self.playing.as_ref().is_some_and(|p| p.shown),
            query_empty: self.query.is_empty(),
            input_empty: self.field_text().0.is_empty(),
            focus,
            target: target.map(|h| (&h.action, h.disabled)),
            label: target.and_then(|h| h.label),
            commit: None,
            cancel: None,
            section: self.section,
            filter: self.filter,
            grid: self.settings.grid,
            tint: self.settings.tint,
            mode: self.settings.mode,
            avatar: self
                .setup
                .as_ref()
                .map_or(self.settings.avatar, |s| s.avatar),
            closing: self
                .setup
                .as_ref()
                .map_or(self.settings.close_to_tray, |s| s.close_to_tray),
            hero: self.hero.as_deref(),
            recent: library::recent(&self.entries, 8).len(),
            keys: self.shows_keys(),
        }
    }

    fn with_ctx<T>(&self, f: impl FnOnce(&Ctx) -> T) -> T {
        f(&self.ctx(self.focused_hit(), &self.focus))
    }

    pub fn wheel(&mut self, dy: f32) {
        self.scroll = (self.scroll - dy).clamp(0.0, self.scroll_max);
    }

    /// A roda so mexe num deslizante com o foco e o rato em cima, e nunca a meio
    /// de uma rolagem; em tudo o resto rola a folha.
    pub fn wheel_at(&mut self, x: f32, y: f32, dy: f32) {
        self.settle();
        self.used(Mode::Mouse);
        if self.drag.is_some() {
            return;
        }
        if let Some((view, most, now)) = self.tab_view
            && view.contains(x, y)
        {
            let from = self.tab_scroll.unwrap_or(now);
            self.tab_scroll = Some((from - dy).clamp(0.0, most));
            return;
        }
        let now = Instant::now();
        // Sobre um botao de som ou o seu deslizante, a roda muda o volume.
        if let Some(channel) = self.volume_at(x, y) {
            self.wheel_rest += dy;
            if self.wheel_rest.abs() >= 24.0 {
                let steps = if self.wheel_rest > 0.0 { 1 } else { -1 };
                self.wheel_rest = 0.0;
                self.vol_hover = Some(channel);
                self.slide(channel.setting(), steps);
            }
            return;
        }
        let scrolling = self
            .scrolled_at
            .is_some_and(|t| now.duration_since(t) < Duration::from_millis(350));
        let slider = (!scrolling)
            .then(|| self.hit_at(x, y))
            .flatten()
            .filter(|h| h.key == self.focus)
            .and_then(|h| match (&h.action, h.track) {
                (Action::Slide(s), Some(t)) if t.inset(-9.0).contains(x, y) => Some(*s),
                _ => None,
            });
        let Some(setting) = slider else {
            self.wheel_rest = 0.0;
            self.scrolled_at = Some(now);
            self.wheel(dy);
            return;
        };
        self.wheel_rest += dy;
        if self.wheel_rest.abs() < 24.0 {
            return;
        }
        let steps = if self.wheel_rest > 0.0 { 1 } else { -1 };
        self.wheel_rest = 0.0;
        if setting != Setting::Scale {
            self.slide(setting, steps);
            return;
        }
        // A escala espera que a roda pare.
        let next = slider::SCALE.nudge(self.level(setting), steps);
        self.pending_scale = Some((next, now));
    }

    pub fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(hit) = self.focused_hit().cloned() else {
            return;
        };
        if hit.disabled {
            self.sfx(Sfx::Error);
            return;
        }
        if hit.kind == Kind::Tab {
            match hit.action {
                Action::Back => {}
                Action::Enter => self.sfx(Sfx::Select),
                Action::ToggleMute => {}
                _ => self.sfx(Sfx::Tab),
            }
            if self.motion() && hit.action != Action::ToggleMute {
                if self.flash.is_none() {
                    self.flash = Some((hit.key, hit.action, Instant::now()));
                }
                return;
            }
        } else {
            match hit.action {
                Action::None
                | Action::Cycle(_)
                | Action::Slide(_)
                | Action::PickLang(_)
                | Action::Pick(_)
                | Action::PickMode(_)
                | Action::PickClosing(_)
                | Action::PickAvatar(_)
                | Action::ResetSettings
                | Action::ToggleMute
                | Action::Volume(_)
                | Action::Play(_)
                | Action::Feature(_)
                | Action::CloseDialog
                | Action::CancelBand
                | Action::Confirm
                | Action::Ok
                | Action::StopSession
                | Action::Quit
                | Action::Details(_)
                | Action::Notices
                | Action::Update
                | Action::CheckUpdate
                | Action::Search
                | Action::CycleLauncher(_)
                | Action::ToggleFavorite(_)
                | Action::ToggleHidden(_)
                | Action::Dismiss(_)
                | Action::DismissAll
                | Action::AddGame
                | Action::EditGame(_)
                | Action::RemoveGame(_)
                | Action::BrowseProgram
                | Action::BrowseCover
                | Action::RemoveCover
                | Action::SubmitGame
                | Action::Field(_)
                | Action::Rename(_)
                | Action::OriginalName(_)
                | Action::Back
                | Action::Hub(_)
                | Action::ShowLauncher(_)
                | Action::SetupNext
                | Action::SetupBack
                | Action::SetupScan
                | Action::SetupToggle(_)
                | Action::Key(_) => {}
                _ => self.sfx(Sfx::Select),
            }
        }
        self.run(hit.action, window, cx);
    }

    /* ---------- ecras ---------- */

    pub fn go(&mut self, view: View) {
        if self.view == view {
            return;
        }
        self.release();
        if self.motion() {
            self.anim.ghost = Some((self.view_layers.clone(), Instant::now()));
            self.anim.view = Some(Instant::now());
            self.anim.title = (view != View::Inicio).then(|| (view, Instant::now()));
            self.anim.dir = 0.0;
        }
        self.view = view;
        self.launcher_detail = None;
        self.scroll = 0.0;
        self.refocus();
    }

    fn swap_view(&mut self) {
        self.anim.dir = 0.0;
        if self.motion() {
            self.anim.ghost = Some((self.view_layers.clone(), Instant::now()));
            self.anim.view = Some(Instant::now());
        }
        self.refocus();
    }

    fn set_filter(&mut self, filter: Filter) {
        self.filter = filter;
        self.query.clear();
        self.scroll = 0.0;
        self.tab_scroll = None;
    }

    pub fn open_dialog(&mut self, dialog: Dialog, quiet: bool) {
        if self.dialog.is_none() {
            self.openers = Some(self.focus.clone());
        }
        if !quiet {
            self.sfx(Sfx::Open);
        }
        self.anim.dialog = self.motion().then(Instant::now);
        self.dialog = Some(dialog);
        self.refocus();
    }

    /// Fecha a janela e a que estiver por baixo.
    pub(crate) fn close_all_dialogs(&mut self) {
        self.under = None;
        self.close_dialog();
    }

    /// Uma janela por cima da atual: ao fechar volta-se a essa.
    pub(crate) fn open_over(&mut self, dialog: Dialog) {
        let focus = self.focus.clone();
        self.under = self.dialog.clone().map(|d| (d, focus));
        self.open_dialog(dialog, true);
    }

    pub fn close_dialog(&mut self) {
        self.osk = None;
        self.form = None;
        self.marked = None;
        if let Some((under, focus)) = self.under.take() {
            self.dialog = Some(under);
            self.focus = focus;
            self.refocus();
            return;
        }
        let closed = self.dialog.take();
        let opener = self.openers.take();
        if let Some(Dialog::Search {
            previous,
            filter,
            from,
        }) = closed
        {
            self.go(from);
            self.anim.title = None;
            self.query = previous;
            self.filter = filter;
            self.scroll = 0.0;
        }
        if let Some(o) = opener {
            self.focus = o;
        }
    }

    /// A busca abre sempre por cima da biblioteca. `idle`: sem pedir texto.
    fn open_search(&mut self, idle: bool) {
        let previous = self.query.clone();
        let filter = self.filter;
        let from = self.view;
        let opener = self.focus.clone();
        if from != View::Biblioteca {
            self.filter = Filter::All;
            self.go(View::Biblioteca);
            self.anim.title = None;
        }
        self.input = previous.clone();
        self.input_selected = !previous.is_empty();
        self.search_idle = idle;
        self.open_dialog(
            Dialog::Search {
                previous,
                filter,
                from,
            },
            false,
        );
        self.openers = Some(opener);
        if !idle {
            self.activate_field(true);
        }
    }

    /// Um campo foi ativado: com o controle, abre o teclado no ecra.
    fn activate_field(&mut self, with_dialog: bool) {
        if self.mode() != Mode::Pad {
            return;
        }
        let field = self.typing_field();
        let (text, selected) = self.field_text();
        self.osk = Some(Osk {
            shift: text.is_empty() && !matches!(self.dialog, Some(Dialog::Search { .. })),
            accents: false,
            before: (text.to_string(), selected),
            with_dialog,
            field,
        });
        self.anim.dialog = self.motion().then(Instant::now);
        self.focus = "osk:q".into();
    }

    fn cancel_osk(&mut self) {
        let Some(o) = self.osk.take() else { return };
        self.sfx(Sfx::Back);
        if let Some(field) = o.field {
            if let Some(form) = &mut self.form {
                *form.field_mut(field) = o.before.0;
                form.name_fresh = field == Field::Name && o.before.1;
            }
            self.focus = field.key().into();
            return;
        }
        (self.input, self.input_selected) = o.before;
        self.input_changed();
        if o.with_dialog {
            self.close_dialog();
        } else {
            self.focus = "field".into();
        }
    }

    /// "OK" do teclado no ecra.
    fn accept_osk(&mut self) {
        let Some(o) = self.osk.take() else {
            return;
        };
        if let Some(field) = o.field {
            self.sfx(Sfx::Select);
            self.leave_field(field);
        } else if self.setup.is_some() {
            self.sfx(Sfx::Select);
            self.focus = "setup:next".into();
        } else {
            self.commit_input();
        }
    }

    fn osk_key(&mut self, key: Key) {
        let Some(o) = &mut self.osk else { return };
        match key {
            Key::Char(c) => {
                let c = if o.shift { osk::upper(c) } else { c };
                o.shift = false;
                self.type_text(&c.to_string());
            }
            Key::Erase => self.erase(),
            Key::Space => self.type_text(" "),
            Key::Shift => {
                o.shift = !o.shift;
                self.sfx(Sfx::Toggle);
            }
            Key::Page => {
                o.accents = !o.accents;
                self.sfx(Sfx::Tab);
            }
            Key::Ok => self.accept_osk(),
        }
    }

    /// O campo da janela de juntar que recebe a escrita.
    pub fn typing_field(&self) -> Option<Field> {
        if !matches!(self.dialog, Some(Dialog::GameForm { .. })) {
            return None;
        }
        match &self.osk {
            Some(o) => o.field,
            None => Field::from_key(&self.focus),
        }
    }

    /// Ha um campo de texto a receber escrita?
    pub fn text_field(&self) -> bool {
        self.typing_field().is_some()
            || self.dialog.as_ref().is_some_and(Dialog::has_input)
            || self
                .setup
                .as_ref()
                .is_some_and(|s| s.step == Step::Name && self.dialog.is_none())
    }

    /// O texto do campo ativo, e se esta todo selecionado.
    pub fn field_text(&self) -> (&str, bool) {
        match (self.typing_field(), &self.form) {
            (Some(f), Some(form)) => (form.field(f), f == Field::Name && form.name_fresh),
            _ => (&self.input, self.input_selected),
        }
    }

    /// Muda o texto do campo ativo.
    fn edit_text(&mut self, change: impl FnOnce(&mut String, &mut bool, usize)) {
        if let Some(field) = self.typing_field() {
            let own = std::env::current_exe().ok();
            if let Some(form) = &mut self.form {
                let mut selected = field == Field::Name && form.name_fresh;
                change(form.field_mut(field), &mut selected, field.limit());
                form.changed(field, own.as_deref());
            }
            return;
        }
        let limit = match self.dialog {
            Some(Dialog::Rename(_)) => osk::NAME_LIMIT,
            _ => osk::LIMIT,
        };
        change(&mut self.input, &mut self.input_selected, limit);
        self.input_changed();
    }

    /// Antes de escrever: o foco volta ao campo unico, se ha so um.
    fn focus_field(&mut self) {
        if self.osk.is_none() && self.typing_field().is_none() {
            self.focus = "field".into();
            self.search_idle = false;
        }
    }

    /// Texto escrito num campo (teclado, teclado no ecra, colar ou roteiro).
    pub fn type_text(&mut self, text: &str) {
        if !self.text_field() {
            return;
        }
        self.focus_field();
        self.sfx(Sfx::Type);
        self.edit_text(|t, selected, limit| osk::insert(t, selected, text, limit));
    }

    /// Texto em composicao no IME; vazio desiste dele. A procura so muda quando
    /// for confirmado.
    pub fn compose_text(&mut self, text: &str) {
        if !self.text_field() || text.is_empty() {
            self.marked = None;
            return;
        }
        self.focus_field();
        // Como ao escrever: o que esta selecionado da lugar ao novo.
        if self.field_text().1 {
            self.edit_text(|t, selected, _| {
                t.clear();
                *selected = false;
            });
        }
        self.marked = Some(text.to_string());
    }

    /// Texto confirmado, do teclado ou do IME.
    pub fn commit_text(&mut self, text: &str) {
        self.marked = None;
        // Um IME que desiste manda texto vazio: nao apaga a selecao.
        if !text.is_empty() {
            self.type_text(text);
        }
    }

    fn input_changed(&mut self) {
        if matches!(self.dialog, Some(Dialog::Search { .. })) {
            self.query = self.input.clone();
            self.scroll = 0.0;
        }
    }

    pub fn erase(&mut self) {
        if !self.text_field() {
            return;
        }
        self.sfx(Sfx::Type);
        self.edit_text(|t, selected, _| osk::erase(t, selected));
    }

    /// Ctrl+A: o que se escrever a seguir substitui o texto.
    pub fn select_text(&mut self) {
        match self.typing_field() {
            Some(Field::Name) => {
                if let Some(form) = &mut self.form {
                    form.name_fresh = true;
                }
            }
            Some(field) => {
                if let Some(form) = &mut self.form {
                    form.field_mut(field).clear();
                }
            }
            None => self.input_selected = !self.input.is_empty(),
        }
    }

    /// Acabou-se de escrever num campo: o caminho passa ao nome, o resto grava.
    fn leave_field(&mut self, field: Field) {
        if field == Field::Path {
            self.focus = Field::Name.key().into();
        } else {
            self.focus = field.key().into();
        }
    }

    fn commit_input(&mut self) {
        // Um clique no "OK" a meio de uma composicao leva o que se ve.
        if let Some(text) = self.marked.take() {
            self.edit_text(|t, selected, limit| osk::insert(t, selected, &text, limit));
        }
        if let Some(field) = self.typing_field() {
            self.osk = None;
            if field == Field::Path {
                self.sfx(Sfx::Select);
                self.leave_field(field);
            } else {
                self.submit_form();
            }
            return;
        }
        if let Some(Dialog::Rename(key)) = self.dialog.clone() {
            self.apply_rename(&key);
            return;
        }
        if self.dialog.is_none() {
            if self.setup.is_some() {
                self.setup_next();
            }
            return;
        }
        self.osk = None;
        match self.dialog.take() {
            Some(Dialog::Search { .. }) => {
                self.sfx(Sfx::Select);
                self.query = self.input.trim().to_string();
                self.openers = None;
                self.go(View::Biblioteca);
                self.scroll = 0.0;
                self.refocus();
                // Com resultados, o foco vai para o primeiro.
                if let Some(&i) = self.shown_games().first() {
                    self.focus = format!("g:{}", self.entries[i].key);
                }
            }
            Some(Dialog::Name) => {
                self.sfx(Sfx::Select);
                let name = self.input.trim();
                self.settings.name = if name.is_empty() || name == msg::player() {
                    DEFAULT_NAME.into()
                } else {
                    name.into()
                };
                self.persist.set_setting("name", &self.settings.name);
                if let Some(o) = self.openers.take() {
                    self.focus = o;
                }
            }
            other => self.dialog = other,
        }
    }

    pub fn toggle_mute(&mut self) {
        let on = !Channel::ALL.iter().any(|c| c.audible(&self.settings));
        for channel in Channel::ALL {
            self.remember_volume(channel);
            if channel.audible(&self.settings) != on {
                let before = self.vol_remembered[channel.index()];
                channel.toggle(&mut self.settings, before);
            }
        }
        self.sound_changed();
        if on {
            self.sfx(Sfx::Toggle);
        }
    }

    pub(crate) fn save_settings(&self) {
        // Na configuracao o idioma, o tema e o modo so contam no fim.
        let mut settings = self.settings.clone();
        if let Some(s) = &self.setup {
            s.restore(&mut settings);
        }
        for (key, value) in settings.entries() {
            self.persist.set_setting(key, &value);
        }
    }

    /// Passa os ajustes ao som e ao comando e grava-os.
    fn settings_changed(&mut self) {
        self.save_settings();
        self.apply_sound();
        self.sync_audio();
        self.sync_pad();
    }

    /// Um passo num ajuste (`wrap`: os numeros dao a volta).
    fn change(&mut self, setting: Setting, d: i8, wrap: bool, window: &mut Window) {
        if let Setting::Music | Setting::Sfx = setting
            && let Some(channel) = Channel::of(setting)
        {
            self.toggle_channel(channel);
            return;
        }
        let before = self.theme();
        match setting {
            Setting::AutoStart => {
                let done = autostart::set(self.registry.as_ref(), !self.autostart_on);
                self.refresh_autostart();
                if let Err(e) = done {
                    log::warn!("arranque: {e}");
                    self.open_dialog(Dialog::Message(msg::autostart_refused().into()), true);
                    self.sfx(Sfx::Alert);
                    return;
                }
            }
            Setting::Fullscreen => {
                window.toggle_fullscreen();
                self.fullscreen_now = !self.fullscreen_now;
            }
            _ => {
                let mut found = self.found_launchers();
                found.retain(|&l| l != LauncherId::Added);
                self.settings.step(setting, d, wrap, &found);
            }
        }
        match setting {
            Setting::Bar => self.apply_title_bar(),
            Setting::Language => self.apply_language(),
            Setting::Join | Setting::Preferred => {
                if !self.settings.join && self.filter == Filter::Repeated {
                    self.filter = Filter::All;
                }
                self.rebuild();
            }
            Setting::Mode | Setting::Tint => self.retheme(before),
            _ => {}
        }
        self.settings_changed();
        self.sfx(Sfx::Toggle);
    }

    fn apply_title_bar(&mut self) {
        if let Some(hwnd) = self.hwnd {
            titlebar::set_native(hwnd, self.settings.bar == Bar::Windows);
        }
        self.reveal_pending = true;
    }

    /* ---------- jogos juntados a mao e nomes ---------- */

    /// A entrada em que esta um jogo.
    pub fn entry_of(&self, id: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|e| e.variants.iter().any(|g| g.id == id))
    }

    /// Abre a janela de juntar um jogo, ou a de alterar o de `editing`.
    pub fn open_form(&mut self, editing: Option<String>) {
        let form = match &editing {
            Some(id) => match self.added.iter().find(|g| &g.id == id) {
                Some(game) => GameForm::edit(game),
                None => return,
            },
            None => GameForm::default(),
        };
        self.sfx(Sfx::Open);
        let dialog = Dialog::GameForm { editing };
        if self.dialog.is_some() {
            self.open_over(dialog);
        } else {
            self.open_dialog(dialog, true);
        }
        // Ao alterar, o que mais se muda e o nome.
        let first = match self.dialog {
            Some(Dialog::GameForm { editing: Some(_) }) => Field::Name,
            _ => Field::Path,
        };
        self.form = Some(form);
        self.focus = first.key().into();
    }

    fn browse(&mut self, pick: Pick, cx: &mut Context<Self>) {
        if self.form.is_none() || self.picking {
            return;
        }
        self.sfx(Sfx::Select);
        match &mut self.picker {
            Picker::Scripted(answers) => {
                let chosen = answers.pop_front().flatten();
                self.picked(pick, chosen);
            }
            Picker::Windows => {
                let Some(hwnd) = self.hwnd else { return };
                let answer = form::ask_windows(hwnd, pick);
                self.picking = true;
                cx.spawn(async move |this, cx| {
                    let chosen = answer.recv().await.ok().flatten();
                    let _ = this.update(cx, |app, cx| {
                        app.picking = false;
                        app.picked(pick, chosen);
                        cx.notify();
                    });
                })
                .detach();
            }
        }
    }

    fn picked(&mut self, pick: Pick, chosen: Option<PathBuf>) {
        let (Some(path), Some(form)) = (chosen, self.form.as_mut()) else {
            return;
        };
        match pick {
            Pick::Program => {
                let own = std::env::current_exe().ok();
                form.take_program(&path, own.as_deref());
                if form.error.is_none() {
                    self.focus = Field::Name.key().into();
                }
            }
            Pick::Cover => form.take_cover(&path),
        }
        if self.form.as_ref().is_some_and(|f| f.error.is_some()) {
            self.sfx(Sfx::Error);
        }
    }

    /// Ficheiros largados sobre a janela.
    pub fn dropped(&mut self, paths: &[PathBuf]) {
        let kind = |p: &PathBuf, list: &[&str]| {
            p.extension()
                .is_some_and(|e| list.iter().any(|x| e.eq_ignore_ascii_case(x)))
        };
        let program = paths.iter().find(|p| kind(p, &["exe", "lnk"])).cloned();
        if self.form.is_some() && self.osk.is_none() {
            let image = paths
                .iter()
                .find(|p| kind(p, &["png", "jpg", "jpeg", "webp"]));
            if let Some(image) = image.cloned() {
                self.picked(Pick::Cover, Some(image));
            }
            self.picked(Pick::Program, program);
        } else if let Some(program) = program
            && self.screen == Screen::Main
            && self.dialog.is_none()
            && !self.overlay()
        {
            self.open_form(None);
            self.picked(Pick::Program, Some(program));
        }
    }

    fn submit_form(&mut self) {
        let Some(Dialog::GameForm { editing }) = self.dialog.clone() else {
            return;
        };
        self.osk = None;
        self.marked = None;
        let own = std::env::current_exe().ok();
        let Some(form) = self.form.as_mut() else {
            return;
        };
        let target = match form.check(&self.added, editing.as_deref(), own.as_deref()) {
            Ok(t) => t,
            Err(e) => {
                form.error = Some(e);
                self.focus = Field::Path.key().into();
                self.sfx(Sfx::Error);
                return;
            }
        };
        let old = self
            .added
            .iter()
            .find(|g| Some(&g.id) == editing.as_ref())
            .cloned();
        // O identificador nao muda ao alterar: as horas ficam com o jogo.
        let id = old
            .as_ref()
            .map_or_else(|| form::new_id(&target.exe, &self.added), |g| g.id.clone());
        let name = match form.name.trim() {
            "" => orbe_core::default_name(&target.exe),
            name => name.to_string(),
        };
        let cover = match &form.cover {
            Cover::None => None,
            Cover::Saved(file) => Some(file.clone()),
            Cover::Chosen(source) => {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis());
                match form::save_cover(source, &self.covers, &id, stamp) {
                    Some(file) => Some(file),
                    None => {
                        form.error = Some(FormError::Image);
                        self.sfx(Sfx::Error);
                        return;
                    }
                }
            }
        };
        if let Some(previous) = old.as_ref().and_then(|g| g.cover.as_ref())
            && Some(previous) != cover.as_ref()
        {
            form::delete_cover(&self.covers, previous);
        }
        let game = AddedGame {
            id: id.clone(),
            name,
            exe: target.exe,
            args: form.args.trim().to_string(),
            cover,
            added: old.as_ref().map_or_else(now_unix, |g| g.added),
        };
        self.persist.put_added(&game);
        self.persist.set_name(&id, None);
        self.renames.remove(&id);
        if old.is_none() {
            // Quem o junta quer ve-lo, mesmo que antes o tivesse ocultado.
            self.persist.set_hidden(&id, false);
        }
        self.added = self.persist.added_games();
        self.rebuild();
        self.sfx(Sfx::Notify);
        let key = self.entry_of(&id).map(|e| e.key.clone());
        let under = self.under.take();
        self.close_dialog();
        if old.is_none() {
            self.show_toast(msg::game_added().into());
        }
        // Volta-se aos detalhes (a chave pode ter mudado com o nome).
        match (under, key) {
            (Some((Dialog::Details(_), _)), Some(key)) => {
                self.dialog = Some(Dialog::Details(key));
                self.focus = "det:editar".into();
            }
            (_, Some(key)) if self.view == View::Biblioteca => {
                self.focus = format!("g:{key}");
                self.reveal_pending = true;
            }
            _ => {}
        }
    }

    fn remove_game(&mut self, key: &str) {
        let Some(id) = self
            .entry(key)
            .filter(|e| e.launcher() == LauncherId::Added)
            .map(|e| e.game().id.clone())
        else {
            self.close_dialog();
            return;
        };
        if let Some(cover) = self
            .added
            .iter()
            .find(|g| g.id == id)
            .and_then(|g| g.cover.as_ref())
        {
            form::delete_cover(&self.covers, cover);
        }
        self.persist.remove_added(&id);
        self.persist.set_name(&id, None);
        self.renames.remove(&id);
        self.added = self.persist.added_games();
        self.rebuild();
        self.close_all_dialogs();
        self.refocus();
    }

    /// Da (ou tira, com `None`) um nome a todas as copias de um jogo.
    fn set_names(&mut self, key: &str, name: Option<&str>) {
        let Some(entry) = self.entry(key) else { return };
        let ids: Vec<String> = entry.variants.iter().map(|g| g.id.clone()).collect();
        for id in ids {
            self.persist.set_name(&id, name);
            match name {
                Some(name) => self.renames.insert(id, name.to_string()),
                None => self.renames.remove(&id),
            };
        }
        self.rebuild();
    }

    fn apply_rename(&mut self, key: &str) {
        self.osk = None;
        let name = self.input.trim().to_string();
        let original = self.entry(key).and_then(|e| {
            e.originals
                .first()
                .cloned()
                .or_else(|| Some(e.name.clone()))
        });
        if !name.is_empty() {
            let back = Some(&name) == original.as_ref();
            self.set_names(key, (!back).then_some(name.as_str()));
        }
        self.sfx(Sfx::Select);
        self.close_dialog();
    }

    fn pick(&mut self, tint: Tint) {
        if self.settings.tint == tint {
            return;
        }
        let before = self.theme();
        self.settings.tint = tint;
        self.retheme(before);
        self.intro.bounce = (self.setup.is_some() && self.motion()).then(Instant::now);
        self.settings_changed();
        self.sfx(Sfx::Toggle);
    }

    fn pick_mode(&mut self, mode: ColorMode) {
        if self.settings.mode == mode {
            return;
        }
        let before = self.theme();
        self.settings.mode = mode;
        self.retheme(before);
        self.intro.bounce = self.motion().then(Instant::now);
        self.settings_changed();
        self.sfx(Sfx::Toggle);
    }

    fn pick_avatar(&mut self, avatar: Avatar) {
        if self.settings.avatar == avatar {
            return;
        }
        self.settings.avatar = avatar;
        self.save_settings();
        self.sfx(Sfx::Toggle);
    }

    /// Ctrl + "=", "-" e "0": a escala da interface.
    pub fn key_ctrl(&mut self, key: &str) -> bool {
        self.settle();
        self.used(Mode::Keyboard);
        let before = self.level(Setting::Scale);
        let next = match key {
            "a" if self.text_field() => {
                self.select_text();
                return true;
            }
            "=" | "+" => slider::SCALE.nudge(before, 1),
            "-" | "_" => slider::SCALE.nudge(before, -1),
            "0" => 100,
            _ => return false,
        };
        if next != self.settings.scale {
            self.apply_level(Setting::Scale, next);
            self.save_settings();
            self.sfx(Sfx::Toggle);
        }
        self.show_toast(msg::scale_toast(self.settings.scale));
        true
    }

    /// Ajustes de fabrica. Favoritos, ocultos, sessoes e nome ficam.
    fn reset_settings(&mut self) {
        let before = self.theme();
        self.pending_scale = None;
        self.settings = self.settings.reset();
        self.retheme(before);
        if self.autostart_on {
            if let Err(e) = autostart::set(self.registry.as_ref(), false) {
                log::warn!("arranque: {e}");
            }
            self.refresh_autostart();
        }
        self.settings_changed();
        self.rebuild();
        self.reveal_pending = true;
        self.show_toast(msg::settings_restored().into());
    }

    /// Fechar a janela esconde-a na bandeja? Na primeira configuracao a escolha
    /// ainda nao esta gravada; com uma janela do Windows aberta, escondida a
    /// nossa, essa ficava sozinha.
    pub(crate) fn keeps_in_tray(&self) -> bool {
        self.settings.close_to_tray
            && !self.picking
            && !self.setup.as_ref().is_some_and(|s| !s.replay)
    }

    /// Para a bandeja: calada, sem entrada e sem desenhar; o tempo de jogo conta.
    fn hide_in_tray(&mut self) {
        let Some(hwnd) = self.hwnd else { return };
        self.release();
        oscursor::release();
        // O X nao pode voltar aceso.
        titlebar::let_go();
        if tray::close_to(hwnd) {
            self.visible = false;
            self.sync_audio();
            self.sync_pad();
        } else {
            sys::minimize(hwnd);
        }
    }

    pub fn tray_event(&mut self, event: tray::Event, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            tray::Event::Quit => cx.quit(),
            tray::Event::Shown => {
                self.visible = !self.hwnd.is_some_and(sys::minimized);
                self.active = window.is_window_active();
                self.window_changed(window);
                self.focus_window(window, cx);
                self.start_heartbeat(window, cx);
                cx.notify();
            }
        }
    }

    /// Pediram para fechar a janela: vai para a bandeja ou, com "Confirmar ao
    /// sair", abre a pergunta do "Sair" e fica. Devolve se pode fechar ja.
    pub fn close_requested(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match self.band.as_ref().map(|b| &b.kind) {
            // A meio da troca do programa a janela fica: fecha-se sozinha.
            Some(BandKind::Install) => return false,
            // A descarga desiste-se antes de perguntar.
            Some(BandKind::Download) => self.cancel_band(),
            _ => {}
        }
        let asking = matches!(self.dialog, Some(Dialog::Quit));
        let decision = titlebar::on_close(self.keeps_in_tray(), self.settings.confirm_quit, asking);
        match decision {
            titlebar::Close::Now => return true,
            titlebar::Close::Tray => {
                // A pergunta do "Sair" nao fica a espera de quem escolheu fechar.
                if asking {
                    self.close_dialog();
                }
                self.hide_in_tray();
                cx.notify();
                return false;
            }
            titlebar::Close::Ask | titlebar::Close::Wait => {}
        }
        if decision == titlebar::Close::Ask {
            self.settle();
            self.sfx(Sfx::Alert);
            self.open_dialog(Dialog::Quit, true);
        }
        if let Some(hwnd) = sys::hwnd(window) {
            sys::restore(hwnd, !self.forced_active);
        }
        cx.notify();
        false
    }

    pub fn toggle_fullscreen(&mut self, window: &mut Window) {
        window.toggle_fullscreen();
        self.fullscreen_now = !self.fullscreen_now;
    }

    fn enter(&mut self, view: View, covered: bool) {
        let now = Instant::now();
        self.screen = Screen::Main;
        self.anim.login_intro = None;
        if self.motion() {
            if !covered {
                self.anim.leave_login = Some((self.view_layers.clone(), now));
            }
            self.anim.home_intro = (view == View::Inicio).then_some(now);
            self.anim.title = (view != View::Inicio).then_some((view, now));
        }
        self.audio.send(Sound::Scene(Scene::Main));
        self.view = view;
        self.scroll = 0.0;
        self.last_hero = now;
        self.last_news = now;
        self.refocus();
    }

    /* ---------- faixa de ligacao ---------- */

    pub fn open_band(&mut self, kind: BandKind, messages: Vec<String>, min: Duration) {
        self.sfx(if kind == BandKind::Launch {
            Sfx::Launch
        } else {
            Sfx::Connect
        });
        self.anim.band_close = None;
        self.band = Some(Band {
            kind,
            started: Instant::now(),
            min,
            messages,
            opener: self.focus.clone(),
        });
        self.focus = "bcancel".into();
        if self
            .band
            .as_ref()
            .is_some_and(|b| b.kind == BandKind::Login)
        {
            self.refocus();
        }
    }

    /// Progresso 0..1: chega a 90% e espera pela leitura.
    pub fn band_progress(&self) -> f32 {
        let Some(b) = &self.band else { return 0.0 };
        match b.kind {
            BandKind::Download => return self.update.progress(),
            BandKind::Install => return 1.0,
            _ => {}
        }
        let t = (b.started.elapsed().as_secs_f32() / b.min.as_secs_f32()).min(1.0);
        // Na configuracao a barra segue os launchers ja lidos.
        if b.kind == BandKind::Setup
            && let Some(s) = &self.setup
        {
            let reads = s.read();
            // Cada leitura acabada empurra a barra aos poucos, sem saltos.
            let step = |at: &Instant| {
                if self.motion() {
                    intro::ease_out(at.elapsed().as_secs_f32() / 0.25)
                } else {
                    1.0
                }
            };
            let read = reads.iter().map(|r| step(&r.1)).sum::<f32>() / LauncherId::ALL.len() as f32;
            let t = if self.motion() {
                1.0 - (1.0 - t).powi(2)
            } else {
                t
            };
            return if s.pending {
                t.min(read).min(0.95)
            } else if reads.len() < LauncherId::ALL.len() {
                t
            } else {
                t.min(read)
            };
        }
        let waiting = b.kind != BandKind::Launch && self.scanning;
        t.min(if waiting { 0.9 } else { 1.0 })
    }

    pub(crate) fn close_band(&mut self) -> Option<Band> {
        self.anim.band_close = self.motion().then(Instant::now);
        self.band.take()
    }

    fn finish_band(&mut self, cx: &mut Context<Self>) {
        let Some(band) = self.close_band() else {
            return;
        };
        match band.kind {
            BandKind::Setup => {
                self.sfx(Sfx::Found);
                if let Some(s) = &mut self.setup {
                    s.step = Step::Launchers;
                }
                let motion = self.motion();
                self.intro.turn(motion, 1.0, Step::Scan.index());
                self.intro.listed = motion.then(Instant::now);
                self.refocus();
            }
            BandKind::Login => {
                self.sfx(Sfx::Connected);
                // Vindo da configuracao, o fundo da entrada dissolve-se no Inicio.
                if std::mem::take(&mut self.intro.entering) && self.motion() {
                    let layers = std::mem::take(&mut self.intro.backdrop);
                    self.intro.cover = Some((layers, Instant::now()));
                }
                self.enter(View::Inicio, true);
            }
            BandKind::Rescan => {
                self.sfx(Sfx::Found);
                if self.view != View::Launchers {
                    self.go(View::Launchers);
                }
                self.launcher_detail = None;
                self.focus = band.opener;
                let n = self.entries.len();
                self.show_toast(msg::games_found(n));
            }
            // Estas acabam quando o trabalho acaba (`update`).
            BandKind::Download | BandKind::Install => {}
            BandKind::Launch => {
                if let Some(p) = &mut self.playing {
                    p.shown = true;
                    self.audio.send(Sound::Scene(Scene::Game));
                    self.focus = "lend".into();
                }
            }
        }
        cx.notify();
    }

    /// Saltar a espera minima (tecla ou clique).
    pub fn skip_band(&mut self, cx: &mut Context<Self>) {
        match self.band.as_ref().map(|b| b.kind.clone()) {
            Some(BandKind::Login) => self.finish_band(cx),
            Some(BandKind::Launch) => self.finish_band(cx),
            Some(BandKind::Setup) if self.setup.as_ref().is_some_and(|s| !s.pending) => {
                self.finish_band(cx)
            }
            _ => {}
        }
    }

    fn cancel_band(&mut self) {
        match self.band.as_ref().map(|b| &b.kind) {
            Some(BandKind::Install) => return,
            Some(BandKind::Download) => self.update.cancel(),
            _ => {}
        }
        self.sfx(Sfx::Back);
        if let Some(band) = self.close_band() {
            if band.kind == BandKind::Login {
                self.intro.entering = false;
            }
            if band.kind == BandKind::Launch {
                self.playing = None;
            }
            self.focus = band.opener;
            if band.kind == BandKind::Setup
                && let Some(s) = &mut self.setup
            {
                // Sem resposta que valha; com uma leitura anterior, fica essa.
                s.scan += 1;
                s.pending = false;
                // O que acabou de chegar nesta procura tambem se deita fora.
                if s.arrived.take().is_some() {
                    s.library = None;
                }
                if s.library.is_some() {
                    s.step = Step::Launchers;
                } else {
                    s.step = Step::Closing;
                    self.focus = closing_key(s.close_to_tray).into();
                }
                let motion = self.motion();
                self.intro.turn(motion, -1.0, Step::Scan.index());
            }
        }
    }

    pub fn tick_band(&mut self, cx: &mut Context<Self>) {
        if self.band.as_ref().is_some_and(|b| {
            !matches!(b.kind, BandKind::Download | BandKind::Install)
                && b.started.elapsed() >= b.min
        }) && self.band_progress() >= 0.999
            && !(self.motion()
                && self
                    .band
                    .as_ref()
                    .is_some_and(|b| b.kind == BandKind::Setup)
                && self.setup.as_ref().is_some_and(|s| {
                    // Mais icones a saltar, mais um instante.
                    let hold = intro::HOLD + 0.06 * s.installed().len() as f32;
                    s.arrived
                        .is_some_and(|at| at.elapsed().as_secs_f32() < hold)
                }))
        {
            self.finish_band(cx);
        }
    }

    /* ---------- abrir jogo ---------- */

    fn play(&mut self, key: String) {
        let Some(entry) = self.entry(&key) else {
            return;
        };
        if self.playing.is_some() {
            return;
        }
        let game = entry.game().clone();
        let name = entry.name.clone();
        let opener = if self.dialog.is_some() {
            self.openers.clone().unwrap_or_default()
        } else {
            self.focus.clone()
        };
        self.dialog = None;
        self.under = None;
        self.openers = None;
        self.focus = opener.clone();
        // Um jogo juntado cujo ficheiro saiu dali: diz-se e oferece-se alterar.
        if game.launcher == LauncherId::Added
            && let LaunchTarget::Exe { exe, .. } = &game.launch
            && !exe.is_file()
        {
            self.open_dialog(Dialog::MissingGame(key), true);
            self.sfx(Sfx::Alert);
            return;
        }
        // Vigia os processos antes de abrir, para nao perder o arranque.
        let events = self.source.track(&game);
        if let Err(e) = self.source.launch(&game) {
            self.open_dialog(Dialog::Message(e), true);
            self.sfx(Sfx::Alert);
            return;
        }
        self.open_band(
            BandKind::Launch,
            vec![
                match game.launcher {
                    LauncherId::Added => msg::opening().into(),
                    l => msg::opening_by(i18n::launcher(l, Phrase::By)),
                },
                msg::loading_game(&name),
            ],
            Duration::from_millis(2800),
        );
        self.playing = Some(Playing {
            key,
            name,
            game,
            events,
            started: None,
            shown: false,
            opener,
        });
    }

    fn end_session(&mut self, started: i64, seconds: u64) {
        self.window_do = None;
        let Some(p) = self.playing.take() else { return };
        if self
            .band
            .as_ref()
            .is_some_and(|b| b.kind == BandKind::Launch)
        {
            self.close_band();
        }
        if seconds > 0 {
            self.persist.record_session(&p.game.id, started, seconds);
            self.rebuild();
            self.hero = Some(p.key);
            self.sfx(Sfx::Notify);
            self.show_toast(msg::session_saved().into());
        }
        if self.dialog == Some(Dialog::StopSession) {
            self.dialog = None;
        }
        self.focus = p.opener;
        self.audio.send(Sound::Scene(Scene::Main));
    }

    fn poll_session(&mut self) -> bool {
        let mut changed = false;
        while let Some(p) = &mut self.playing {
            match p.events.try_recv() {
                Ok(SessionEvent::Started { at }) => {
                    p.started = Some((at, Instant::now()));
                    if self.settings.on_launch == OnLaunch::Minimize {
                        self.window_do = Some(WindowDo::Minimize);
                    }
                }
                Ok(SessionEvent::Ended { started, seconds }) => {
                    self.end_session(started, seconds);
                    self.game_closed();
                }
                Ok(SessionEvent::NotDetected) => {
                    let name = p.name.clone();
                    let opener = p.opener.clone();
                    if self
                        .band
                        .as_ref()
                        .is_some_and(|b| b.kind == BandKind::Launch)
                    {
                        self.close_band();
                    }
                    self.playing = None;
                    self.dialog = None;
                    self.focus = opener;
                    self.audio.send(Sound::Scene(Scene::Main));
                    self.open_dialog(Dialog::Message(msg::not_detected(&name)), true);
                    self.sfx(Sfx::Alert);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    let started = p.started;
                    let (at, secs) =
                        started.map_or((now_unix(), 0), |(at, i)| (at, i.elapsed().as_secs()));
                    let detected = started.is_some();
                    self.end_session(at, secs);
                    if detected {
                        self.game_closed();
                    }
                }
            }
            changed = true;
        }
        changed
    }

    fn game_closed(&mut self) {
        if self.settings.on_exit == OnExit::Return {
            self.window_do = Some(WindowDo::Restore);
        }
    }

    /// Minimizar ou voltar, pedido pelos acontecimentos do jogo.
    fn apply_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(what), Some(hwnd)) = (self.window_do.take(), sys::hwnd(window)) else {
            return;
        };
        // Quem a mandou para a bandeja foi o utilizador: o jogo nao mexe nela.
        if tray::hidden() {
            return;
        }
        match what {
            WindowDo::Minimize => sys::minimize(hwnd),
            WindowDo::Restore => {
                // Fora deste quadro: o Windows responde com mensagens a janela.
                let front = !self.forced_active;
                cx.spawn(async move |_, _| sys::restore(hwnd, front))
                    .detach();
            }
        }
    }

    pub fn show_toast(&mut self, text: String) {
        self.toast = Some((text, Instant::now()));
    }

    /* ---------- acoes ---------- */

    pub fn run(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            Action::None => {}
            Action::Volume(channel) => self.toggle_channel(channel),
            Action::Enter => {
                let messages: &[&str] = if self.load_games(cx) {
                    &[msg::loading_library()]
                } else {
                    &[msg::finding_launchers(), msg::reading_libraries()]
                };
                self.open_band(
                    BandKind::Login,
                    messages.iter().map(|m| m.to_string()).collect(),
                    Duration::from_millis(1600),
                );
            }
            Action::LoginSettings => {
                self.load_games(cx);
                self.enter(View::Ajustes, false);
            }
            Action::ToggleMute => self.toggle_mute(),
            Action::Go(view) => {
                if self.dialog.is_some() {
                    self.close_all_dialogs();
                }
                if view == self.view && self.launcher_detail.is_some() {
                    self.launcher_detail = None;
                    self.swap_view();
                } else {
                    self.go(view);
                }
            }
            Action::Dismiss(id) => self.dismiss(vec![id]),
            Action::DismissAll => {
                let all = self.notices().into_iter().map(|n| n.id).collect();
                self.dismiss(all);
            }
            Action::AddGame => self.open_form(None),
            Action::EditGame(id) => self.open_form(Some(id)),
            Action::RemoveGame(key) => {
                self.sfx(Sfx::Alert);
                self.open_over(Dialog::RemoveGame(key));
            }
            Action::BrowseProgram => self.browse(Pick::Program, cx),
            Action::BrowseCover => self.browse(Pick::Cover, cx),
            Action::RemoveCover => {
                if let Some(form) = &mut self.form {
                    form.cover = Cover::None;
                    self.sfx(Sfx::Toggle);
                }
            }
            Action::SubmitGame => self.submit_form(),
            Action::Field(field) => {
                self.sfx(Sfx::Select);
                self.focus = field.key().into();
                self.activate_field(false);
            }
            Action::Rename(key) => {
                let Some(name) = self.entry(&key).map(|e| e.name.clone()) else {
                    return;
                };
                self.input = name;
                self.input_selected = true;
                self.sfx(Sfx::Open);
                self.open_over(Dialog::Rename(key));
                self.focus = "field".into();
                self.activate_field(false);
            }
            Action::OriginalName(key) => {
                self.sfx(Sfx::Toggle);
                self.set_names(&key, None);
                if matches!(self.dialog, Some(Dialog::Rename(_))) {
                    self.close_dialog();
                }
            }
            Action::Back => self.back(),
            Action::Quit if !self.settings.confirm_quit => cx.quit(),
            Action::Quit => {
                self.sfx(Sfx::Alert);
                self.open_dialog(Dialog::Quit, true);
            }
            Action::Layout { grid } => {
                self.settings.grid = grid;
                self.save_settings();
                self.scroll = 0.0;
            }
            Action::SetFilter(f) => self.set_filter(f),
            Action::Library(f) => {
                self.set_filter(f);
                self.go(View::Biblioteca);
            }
            Action::SortStep => {
                self.settings.sort = self.settings.sort.next();
                self.save_settings();
                self.scroll = 0.0;
            }
            Action::Search => self.open_search(false),
            Action::Hub(hub) => {
                let d = hub.index() as isize - self.hub().index() as isize;
                self.sfx(Sfx::Tab);
                self.goto_hub(hub, false, d.signum());
            }
            Action::ShowLauncher(id) => {
                self.settings.set_shown(id, !self.settings.shows(id));
                self.save_settings();
                self.rebuild();
                self.sfx(Sfx::Toggle);
            }
            Action::Setup => self.setup_replay(),
            Action::SetupNext => {
                self.sfx(Sfx::Select);
                self.setup_next();
                if self.setup.as_ref().is_some_and(|s| s.step == Step::Scan) {
                    self.setup_scan(cx);
                }
            }
            Action::SetupBack => self.back(),
            Action::SetupScan => self.setup_scan(cx),
            Action::SetupToggle(id) => {
                if let Some(s) = &mut self.setup {
                    s.toggle(id);
                    self.sfx(Sfx::Toggle);
                }
            }
            Action::Key(key) => self.osk_key(key),
            Action::RecentPage(d) => self.recent_page += d,
            Action::Details(key) => {
                self.sfx(Sfx::Open);
                self.open_dialog(Dialog::Details(key), true);
            }
            Action::Play(key) => self.play(key),
            Action::CycleLauncher(key) => {
                if let Some(e) = self.entries.iter_mut().find(|e| e.key == key) {
                    e.cycle_launcher();
                    let id = e.launcher();
                    self.persist
                        .set_setting(&format!("pref:{key}"), launcher_key(id));
                    self.sfx(Sfx::Toggle);
                }
            }
            Action::ToggleFavorite(key) => {
                if let Some(e) = self.entry(&key) {
                    let on = !e.favorite;
                    for g in e.variants.clone() {
                        self.persist.set_favorite(&g.id, on);
                    }
                    self.rebuild();
                    self.sfx(Sfx::Toggle);
                }
            }
            Action::ToggleHidden(key) => {
                if let Some(e) = self.entry(&key) {
                    let on = !e.hidden;
                    for g in e.variants.clone() {
                        self.persist.set_hidden(&g.id, on);
                    }
                    self.rebuild();
                    self.sfx(Sfx::Toggle);
                }
            }
            Action::Launcher(id) => {
                let was = self.launcher_detail;
                if self.view != View::Launchers {
                    self.go(View::Launchers);
                } else {
                    self.swap_view();
                }
                self.launcher_detail = id;
                if let (None, Some(was)) = (id, was) {
                    self.focus = format!("ln:{}", launcher_key(was));
                }
            }
            Action::LauncherGames(id) => {
                self.set_filter(Filter::Launcher(id));
                self.go(View::Biblioteca);
            }
            Action::Rescan => {
                if self.band.is_none() {
                    self.start_scan(cx);
                    self.open_band(
                        BandKind::Rescan,
                        rescan_messages(&self.found_launchers()),
                        Duration::from_millis(1600),
                    );
                }
            }
            Action::Feature(key) => {
                self.sfx(Sfx::Slide);
                self.feature(key);
                self.last_hero = Instant::now();
            }
            Action::Tick => {
                self.tick += 1;
                self.last_news = Instant::now();
            }
            Action::Notices => {
                self.sfx(Sfx::Open);
                self.open_dialog(Dialog::Notices, true);
            }
            Action::Update => self.ask_update(),
            Action::CheckUpdate => self.check_for_update(true, cx),
            Action::Section(s) => {
                self.release();
                self.section = s;
                self.scroll = 0.0;
                self.refresh_autostart();
            }
            Action::Cycle(setting) => self.change(setting, 1, true, window),
            // Muda-se com esquerda e direita, ou a arrastar.
            Action::Slide(_) => {}
            // Na configuracao, confirmar o que ja esta escolhido avanca.
            Action::Pick(tint) if self.setup.is_some() && self.settings.tint == tint => {
                self.run(Action::SetupNext, window, cx)
            }
            Action::Pick(tint) => self.pick(tint),
            Action::PickLang(lang) if lang == i18n::lang() => {
                self.run(Action::SetupNext, window, cx)
            }
            Action::PickLang(lang) => self.pick_language(lang),
            Action::PickMode(mode) if self.settings.mode == mode => {
                self.run(Action::SetupNext, window, cx)
            }
            Action::PickMode(mode) => self.pick_mode(mode),
            Action::PickClosing(tray) => match &mut self.setup {
                // Confirmar o que ja esta escolhido avanca.
                Some(s) if s.close_to_tray == tray => self.run(Action::SetupNext, window, cx),
                Some(s) => {
                    s.close_to_tray = tray;
                    self.sfx(Sfx::Toggle);
                }
                None => {}
            },
            Action::PickAvatar(avatar) => match &mut self.setup {
                // Confirmar o que ja esta escolhido avanca.
                Some(s) if s.avatar == avatar => self.run(Action::SetupNext, window, cx),
                Some(s) => {
                    let old = std::mem::replace(&mut s.avatar, avatar);
                    if self.motion() {
                        self.intro.flip = Some((old, Instant::now()));
                        self.intro.bounce = Some(Instant::now());
                    }
                    self.sfx(Sfx::Toggle);
                }
                None => self.pick_avatar(avatar),
            },
            Action::OpenAvatar => {
                if self.view != View::Ajustes {
                    self.go(View::Ajustes);
                }
                self.section = Section::Geral;
                self.scroll = 0.0;
                self.focus = format!("av:{}", self.settings.avatar.id());
                self.reveal_pending = true;
            }
            Action::ResetSettings => {
                self.sfx(Sfx::Alert);
                self.open_dialog(Dialog::Reset, true);
            }
            Action::EditName => {
                self.input = self.settings.shown_name().into();
                self.input_selected = true;
                self.search_idle = false;
                self.open_dialog(Dialog::Name, false);
                self.activate_field(true);
            }
            Action::CloseDialog => {
                self.sfx(Sfx::Close);
                self.close_dialog();
            }
            Action::Ok => self.commit_input(),
            Action::Confirm => {
                self.sfx(Sfx::Select);
                match self.dialog {
                    Some(Dialog::Quit) => cx.quit(),
                    Some(Dialog::RemoveGame(ref key)) => {
                        let key = key.clone();
                        self.remove_game(&key);
                    }
                    Some(Dialog::MissingGame(ref key)) => {
                        let id = self
                            .entry(key)
                            .filter(|e| e.launcher() == LauncherId::Added)
                            .map(|e| e.game().id.clone());
                        self.close_dialog();
                        if id.is_some() {
                            self.open_form(id);
                        }
                    }
                    Some(Dialog::Reset) => {
                        self.close_dialog();
                        self.reset_settings();
                    }
                    Some(Dialog::StopSession) => {
                        self.close_dialog();
                        let started = self.playing.as_ref().and_then(|p| p.started);
                        let (at, secs) =
                            started.map_or((now_unix(), 0), |(at, i)| (at, i.elapsed().as_secs()));
                        self.end_session(at, secs);
                    }
                    Some(Dialog::Update) => {
                        self.close_all_dialogs();
                        self.start_update(cx);
                    }
                    Some(Dialog::UpdateByHand) => {
                        self.close_all_dialogs();
                        self.open_update_page();
                    }
                    _ => self.close_dialog(),
                }
            }
            Action::CancelBand => self.cancel_band(),
            Action::StopSession => {
                self.sfx(Sfx::Alert);
                self.open_dialog(Dialog::StopSession, true);
            }
        }
    }

    pub fn feature(&mut self, key: String) {
        if self.hero.as_deref() != Some(&key) {
            if self.motion()
                && let Some(old) = self.hero.clone()
            {
                self.anim.hero = Some((old, Instant::now()));
            }
            self.hero = Some(key);
        }
    }

    pub fn back(&mut self) {
        use commands::Back;
        if self.osk.is_some() {
            self.cancel_osk();
            return;
        }
        // Dos botoes de som volta-se primeiro ao ecra.
        if Channel::from_key(&self.focus).is_some() && !self.vol_return.is_empty() {
            self.leave_volume();
            return;
        }
        // O pedido de voltar nunca apaga o campo: isso e do Esc.
        let effect = self.with_ctx(|c| commands::back(&Ctx { keys: false, ..*c }));
        match effect {
            Back::None | Back::ClearField => {}
            Back::Setup => self.setup_back(),
            Back::CancelKeyboard => self.cancel_osk(),
            Back::CancelBand => self.cancel_band(),
            Back::CloseDialog => {
                self.sfx(Sfx::Back);
                self.close_dialog();
            }
            Back::StopPlaying => {
                self.sfx(Sfx::Alert);
                self.open_dialog(Dialog::StopSession, true);
            }
            // Das linhas dos ajustes, voltar leva primeiro a aba da seccao.
            Back::ToTabs => {
                self.sfx(Sfx::Back);
                self.focus = format!("tab:{}", self.section.id());
            }
            Back::LauncherList => {
                self.sfx(Sfx::Back);
                let was = self.launcher_detail.take();
                self.swap_view();
                if let Some(was) = was {
                    self.focus = format!("ln:{}", launcher_key(was));
                }
            }
            Back::ClearQuery => {
                self.query.clear();
                self.scroll = 0.0;
            }
            Back::Home => {
                self.sfx(Sfx::Back);
                self.go(View::Inicio);
            }
        }
    }

    fn overlay(&self) -> bool {
        self.band.is_some()
            || self.dialog.is_some()
            || self.playing.as_ref().is_some_and(|p| p.shown)
    }

    /// A seccao em que se esta.
    pub fn hub(&self) -> Hub {
        Hub::of(
            self.view,
            matches!(self.dialog, Some(Dialog::Search { .. })),
            self.query.is_empty(),
        )
    }

    fn goto_hub(&mut self, hub: Hub, cycled: bool, dir: isize) {
        self.osk = None;
        if self.dialog.is_some() {
            self.close_all_dialogs();
        }
        match hub {
            Hub::Home => self.go(View::Inicio),
            Hub::Library if self.view == View::Biblioteca => {
                if !self.query.is_empty() {
                    self.query.clear();
                    self.scroll = 0.0;
                    self.swap_view();
                }
            }
            Hub::Library => {
                self.query.clear();
                self.go(View::Biblioteca);
            }
            Hub::Launchers if self.view == View::Launchers => {
                if self.launcher_detail.take().is_some() {
                    self.swap_view();
                }
            }
            Hub::Launchers => self.go(View::Launchers),
            Hub::Search => self.open_search(cycled),
            Hub::Settings => self.go(View::Ajustes),
        }
        if self.motion() {
            self.anim.dir = dir as f32;
        }
    }

    fn section_step(&mut self, d: isize) {
        if !self.with_ctx(commands::section) {
            return;
        }
        let next = self.hub().step(d);
        self.sfx(Sfx::Tab);
        self.goto_hub(next, true, d);
    }

    /// LT/RT e PgUp/PgDn: as abas do lado do ecra.
    fn tab_step(&mut self, d: isize) {
        if !self.with_ctx(commands::tabs) {
            return;
        }
        let step = |i: usize, n: usize| (i as isize + d).rem_euclid(n as isize) as usize;
        self.sfx(Sfx::Tab);
        if self.view == View::Ajustes {
            let i = Section::ALL
                .iter()
                .position(|&s| s == self.section)
                .unwrap_or(0);
            let next = Section::ALL[step(i, Section::ALL.len())];
            self.release();
            self.section = next;
            self.scroll = 0.0;
            self.refresh_autostart();
            self.focus = format!("tab:{}", next.id());
        } else {
            let mut all = vec![Filter::All];
            let tabs = library::tab_launchers(
                &self.found_launchers(),
                &self.entries,
                self.settings.show_hidden,
                self.filter,
            );
            all.extend(tabs.into_iter().map(Filter::Launcher));
            all.push(Filter::Favorites);
            let next = match all.iter().position(|&f| f == self.filter) {
                Some(i) => all[step(i, all.len())],
                None => Filter::All,
            };
            self.set_filter(next);
            self.refocus();
        }
    }

    /// Start no controle: OK do teclado, ou avancar.
    fn start_button(&mut self, cx: &mut Context<Self>) {
        if self.osk.is_some() {
            self.accept_osk();
        } else if self.band.is_some() {
        } else if self.dialog.is_some() {
            if self.text_field() {
                self.commit_input();
            }
        } else if self.setup.is_some() {
            self.sfx(Sfx::Select);
            self.setup_next();
            if self.setup.as_ref().is_some_and(|s| s.step == Step::Scan) {
                self.setup_scan(cx);
            }
        }
    }

    /* ---------- configuracao inicial ---------- */

    pub(crate) fn setup_replay(&mut self) {
        self.release();
        let mut s = Setup::new(&self.settings, true);
        s.scroll = self.scroll;
        self.input = s.name.clone();
        self.input_selected = !s.name.is_empty();
        self.setup = Some(s);
        self.focus = format!("lang:{}", i18n::lang().tag());
        self.screen = Screen::Setup;
        self.anim = Anim::default();
        let motion = self.motion();
        self.intro.open(motion);
        self.refocus();
    }

    /// Passa ao passo seguinte. A procura (`Step::Scan`) e lancada por quem chama.
    pub(crate) fn setup_next(&mut self) {
        let motion = self.motion();
        let Some(s) = &mut self.setup else { return };
        let from = s.step;
        match from.next(s.library.is_some()) {
            Some(next) => {
                if from == Step::Name {
                    s.name = self.input.trim().to_string();
                    self.intro.pulse = motion.then(Instant::now);
                }
                s.step = next;
                if next == Step::Name {
                    self.input = s.name.clone();
                    self.input_selected = !s.name.is_empty();
                }
                self.intro.turn(motion, 1.0, from.index());
                self.focus_step();
            }
            // A procura avanca sozinha quando a faixa fecha.
            None if from == Step::Launchers => self.setup_finish(),
            None => {}
        }
    }

    /// O alvo de partida de cada passo.
    fn focus_step(&mut self) {
        let Some(s) = &self.setup else { return };
        match s.step {
            Step::Language => self.focus = format!("lang:{}", i18n::lang().tag()),
            Step::Name => self.focus = "field".into(),
            Step::Avatar => self.focus = format!("av:{}", s.avatar.id()),
            Step::Theme => self.focus = format!("th:{}", self.settings.tint.id()),
            Step::Closing => self.focus = closing_key(s.close_to_tray).into(),
            Step::Scan | Step::Launchers => self.refocus(),
        }
    }

    fn setup_back(&mut self) {
        let motion = self.motion();
        let before = self.theme();
        let Some(s) = &mut self.setup else { return };
        let from = s.step;
        if from == Step::Name {
            s.name = self.input.trim().to_string();
        }
        let Some(prev) = from.prev() else {
            if !s.replay {
                return;
            }
            // Cancelar uma repeticao: tudo como estava.
            let scroll = s.scroll;
            s.restore(&mut self.settings);
            self.setup = None;
            self.apply_language();
            self.retheme(before);
            self.settings_changed();
            self.intro.open(false);
            self.screen = Screen::Main;
            self.input.clear();
            self.scroll = scroll;
            self.focus = "set:Setup".into();
            self.reveal_pending = true;
            self.sfx(Sfx::Back);
            return;
        };
        s.step = prev;
        if prev == Step::Name {
            self.input = s.name.clone();
            self.input_selected = false;
        }
        self.intro.turn(motion, -1.0, from.index());
        self.focus_step();
        self.sfx(Sfx::Back);
    }

    fn setup_scan(&mut self, cx: &mut Context<Self>) {
        let motion = self.motion();
        let slow = self.slow_scan;
        self.scroll = 0.0;
        let Some(s) = &mut self.setup else { return };
        s.step = Step::Scan;
        s.pending = true;
        s.arrived = None;
        s.scan += 1;
        s.done = setup::Reads::default();
        let (id, done) = (s.scan, s.done.clone());
        let source = self.source;
        self.open_band(
            BandKind::Setup,
            vec![msg::reading_pc().into()],
            Duration::from_millis(if motion { 900 } else { 300 }),
        );
        let task = cx.background_spawn(async move {
            source.scan_reporting(&|launcher| {
                if slow > 0 {
                    let n = LauncherId::ALL.iter().position(|&l| l == launcher);
                    std::thread::sleep(Duration::from_millis(slow * n.map_or(1, |n| 1 + n as u64)));
                }
                if let Ok(mut reads) = done.lock() {
                    reads.push((launcher, Instant::now()));
                }
            })
        });
        cx.spawn(async move |this, cx| {
            let lib = task.await;
            let _ = this.update(cx, |app, cx| {
                if let Some(s) = app.setup.as_mut().filter(|s| s.scan == id) {
                    s.library = Some(lib);
                    s.pending = false;
                    s.arrived = Some(Instant::now());
                }
                app.tick_band(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Grava tudo de uma vez; com animacoes, a janela ainda se despede.
    fn setup_finish(&mut self) {
        let Some(s) = self.setup.take() else { return };
        s.apply(&mut self.settings);
        self.save_settings();
        self.persist.set_setting("name", &self.settings.name);
        self.persist.set_setting(setup::DONE, "1");
        self.input.clear();
        self.filter = Filter::All;
        self.query.clear();
        self.scroll = 0.0;
        if let Some(lib) = s.library {
            self.persist.save_scan(&lib);
            self.apply_library(lib);
        }
        if self.motion() {
            let ghost = intro::still(std::mem::take(&mut self.intro.content));
            self.intro.settle();
            self.intro.finish = Some(intro::Finish {
                at: Instant::now(),
                from: self.intro.win,
                ghost,
            });
            self.refocus();
        } else {
            self.hand_over();
        }
    }

    /// Do fim da configuracao para a passagem de sempre ate ao Inicio.
    fn hand_over(&mut self) {
        self.intro.finish = None;
        self.intro.entering = true;
        self.screen = Screen::Login;
        self.anim = Anim::default();
        self.anim.login_intro = self.motion().then(Instant::now);
        self.open_band(
            BandKind::Login,
            vec![msg::loading_library().into()],
            Duration::from_millis(1600),
        );
    }

    /// Uma entrada a meio de uma animacao: chega-se ja ao fim dela, e so depois se age.
    pub fn settle(&mut self) {
        if self.intro.settle() {
            self.hand_over();
        }
    }

    /// O que a configuracao faz com o passar do tempo: o som da abertura e a entrega.
    pub fn advance_intro(&mut self) {
        // As animacoes desligaram-se entretanto.
        if !self.motion() && self.intro.busy() {
            self.settle();
        }
        if self.intro.pending && self.visible && std::mem::replace(&mut self.intro.shown, true) {
            self.intro.pending = false;
            self.intro.opening = Some(Instant::now());
        }
        if !self.intro.sounded
            && self.intro.opening.is_some()
            && self.intro.opening_t() >= intro::OPEN_SOUND
        {
            self.intro.sounded = true;
            self.sfx(Sfx::Open);
        }
        if self
            .intro
            .finish
            .as_ref()
            .is_some_and(|f| f.at.elapsed().as_secs_f32() >= intro::FINISH)
        {
            self.hand_over();
        }
        self.intro.prune();
    }

    fn details_key(&mut self) {
        if self.with_ctx(commands::dismiss) {
            if let Some(id) = self.focused_notice() {
                self.dismiss(vec![id]);
            }
        } else if let Some(key) = self.with_ctx(commands::details) {
            self.sfx(Sfx::Open);
            self.open_dialog(Dialog::Details(key), true);
        }
    }

    fn search_key(&mut self) {
        if self.with_ctx(commands::search) {
            self.open_search(false);
        }
    }

    fn confirm_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.with_ctx(commands::confirm) {
            commands::Confirm::SkipBand => self.skip_band(cx),
            commands::Confirm::Commit => self.commit_input(),
            commands::Confirm::Keyboard => {
                self.sfx(Sfx::Select);
                self.activate_field(false);
            }
            // Um alvo sem efeito ou desativado: `activate` sabe calar ou avisar.
            commands::Confirm::Activate | commands::Confirm::None => self.activate(window, cx),
        }
    }

    /// Tecla com o nome do GPUI. Devolve `true` se foi usada.
    pub fn key(
        &mut self,
        key: &str,
        shift: bool,
        repeat: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if key != "shift" {
            self.settle();
        }
        self.used(Mode::Keyboard);
        // Um teclado verdadeiro dispensa o do ecra (o texto fica).
        if self.osk.take().is_some() {
            self.focus = "field".into();
        }
        let typing = self.text_field();
        if repeat && key == "enter" {
            return true;
        }
        if self.band.is_some() && !matches!(key, "escape" | "tab" | "shift" | "f11") {
            self.confirm_key(window, cx);
            return true;
        }
        match key {
            "f11" => self.toggle_fullscreen(window),
            "tab" => self.cycle_focus(shift),
            "escape" => {
                // Na janela de juntar o Esc e "Cancelar": os campos vem cheios.
                if typing && self.typing_field().is_none() && !self.field_text().0.is_empty() {
                    self.marked = None;
                    self.edit_text(|t, selected, _| {
                        t.clear();
                        *selected = false;
                    });
                } else {
                    self.back();
                }
            }
            "enter" => {
                if typing && (self.focus == "field" || self.typing_field().is_some()) {
                    self.commit_input();
                } else {
                    self.confirm_key(window, cx);
                }
            }
            "up" => self.direction(Dir::Up, window),
            "down" => self.direction(Dir::Down, window),
            "left" if !(typing && self.focus == "field") => self.direction(Dir::Left, window),
            "right" if !(typing && self.focus == "field") => self.direction(Dir::Right, window),
            "backspace" if typing => self.erase(),
            "pageup" => self.tab_step(-1),
            "pagedown" => self.tab_step(1),
            // Com o campo focado sao letras; fora dele mudam sempre de seccao.
            "q" | "e"
                if !(typing && (self.focus == "field" || self.typing_field().is_some()))
                    && self.with_ctx(commands::section) =>
            {
                self.section_step(if key == "q" { -1 } else { 1 })
            }
            _ if typing => return false,
            "space" => self.confirm_key(window, cx),
            "m" => self.toggle_mute(),
            "/" | "y" => self.search_key(),
            "x" => self.details_key(),
            "delete" if self.with_ctx(commands::dismiss) => self.details_key(),
            _ => return false,
        }
        true
    }

    pub fn pad(&mut self, message: PadMsg, window: &mut Window, cx: &mut Context<Self>) {
        let event = match message {
            PadMsg::Device(info) => {
                self.controller = info;
                cx.notify();
                return;
            }
            PadMsg::Input(event) => event,
        };
        // Sem o foco, ou com um jogo aberto, o controle e de outro.
        if !self.awake() || self.game_running() {
            return;
        }
        self.settle();
        self.used(Mode::Pad);
        match event {
            PadEvent::Confirm => self.touch(false),
            PadEvent::Back => self.touch(true),
            _ => {}
        }
        match event {
            PadEvent::Move(d) => {
                if self.band.is_none() {
                    self.direction(d, window);
                }
            }
            PadEvent::Confirm => self.confirm_key(window, cx),
            PadEvent::Back => self.back(),
            PadEvent::Details if self.osk.is_some() => self.erase(),
            PadEvent::Search if self.osk.is_some() => self.type_text(" "),
            PadEvent::Details => self.details_key(),
            PadEvent::Search => self.search_key(),
            PadEvent::Prev => self.section_step(-1),
            PadEvent::Next => self.section_step(1),
            PadEvent::PrevTab => self.tab_step(-1),
            PadEvent::NextTab => self.tab_step(1),
            PadEvent::Start => self.start_button(cx),
        }
        cx.notify();
    }

    /// A marca toca no item (com o anel no bico) ou recua.
    fn touch(&mut self, back: bool) {
        if !self.marker.visible {
            return;
        }
        self.push = Some((back, Instant::now()));
        if !back && self.motion() {
            let (x, y) = self.marker.to;
            self.ripple = Some((x, y, Instant::now()));
        }
    }

    /* ---------- relogio ---------- */

    fn delay(&self) -> Duration {
        if self.band.is_some()
            || self.flash.is_some()
            || self.push.is_some()
            || self.intro.finish.is_some()
        {
            Duration::from_millis(16)
        } else if self.pending_scale.is_some() || self.view == View::Ajustes {
            // Nos ajustes a roda pode deixar uma escala por aplicar.
            Duration::from_millis(100)
        } else if self.animating() {
            Duration::from_millis(33)
        } else if self.playing.is_some() || self.toast.is_some() {
            Duration::from_millis(250)
        } else {
            Duration::from_millis(1000)
        }
    }

    fn beat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut changed = false;
        if !self.forced_active && !window.is_window_hovered() && self.pointer_left() {
            changed = true;
        }
        // Sem animacoes: o quadro carregado dura um instante.
        if !self.motion()
            && self
                .push
                .is_some_and(|p| p.1.elapsed().as_secs_f32() >= fx::BLINK)
        {
            self.push = None;
            changed = true;
        }
        if let Some((_, _, at)) = &self.flash
            && at.elapsed() >= Duration::from_millis(120)
            && let Some((_, action, _)) = self.flash.take()
        {
            self.run(action, window, cx);
            changed = true;
        }
        if let Some((value, at)) = self.pending_scale
            && at.elapsed() >= WHEEL_SETTLE
        {
            self.apply_level(Setting::Scale, value);
            self.save_settings();
            self.sfx(Sfx::Toggle);
            changed = true;
        }
        if self.intro.finish.is_some() {
            self.advance_intro();
            changed = true;
        }
        let was_band = self.band.is_some();
        self.tick_band(cx);
        changed |= was_band;
        if self.playing.is_some() {
            let shown = self.playing.as_ref().is_some_and(|p| p.shown);
            let secs = self
                .playing
                .as_ref()
                .and_then(|p| p.started)
                .map(|s| s.1.elapsed().as_secs());
            changed |= self.poll_session();
            self.apply_window(window, cx);
            // O relogio da janela "Em jogo" anda de segundo a segundo.
            if shown && self.visible && secs != self.shown_second {
                self.shown_second = secs;
                changed = true;
            }
        }
        if self
            .toast
            .as_ref()
            .is_some_and(|t| t.1.elapsed() > Duration::from_millis(2600))
        {
            self.toast = None;
            changed = true;
        }
        let now = sys::local_now();
        if now.minute != self.now.minute {
            self.now = now;
            changed = true;
        }
        self.sync_pad();
        if self.animating() {
            changed = true;
            if self.screen == Screen::Main && self.view == View::Inicio && !self.overlay() {
                if self.last_news.elapsed() > Duration::from_secs(9)
                    && !self.focus.starts_with("tk")
                {
                    self.last_news = Instant::now();
                    self.tick += 1;
                }
                let on_hero = self.focus == "playhero"
                    || self.focus == "hero"
                    || self.focus.starts_with("feat:");
                if self.settings.rotate
                    && !on_hero
                    && self.last_hero.elapsed() > Duration::from_secs(7)
                {
                    self.last_hero = Instant::now();
                    let r = library::recent(&self.entries, 3);
                    if r.len() > 1 {
                        let at = r
                            .iter()
                            .position(|&i| Some(&self.entries[i].key) == self.hero.as_ref());
                        let next = r[at.map_or(0, |a| (a + 1) % r.len())];
                        self.feature(self.entries[next].key.clone());
                    }
                }
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// (Re)arranca o temporizador; chamado tambem quando a janela volta a ter foco.
    pub fn start_heartbeat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.heartbeat = Some(cx.spawn_in(window, async move |this, cx| {
            loop {
                let Ok(delay) = this.update(cx, |app, _| app.delay()) else {
                    break;
                };
                cx.background_executor().timer(delay).await;
                if this
                    .update_in(cx, |app, window, cx| app.beat(window, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
    }
}

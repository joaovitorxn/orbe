//! O que cada botao faz agora. O tratamento da entrada (`App`) e a barra de comandos
//! perguntam as mesmas funcoes, para uma dica nunca prometer o que nao acontece.

use crate::action::{Action, Field, Hub, Section, View};
use crate::app::{BandKind, Dialog};
use crate::i18n::strings as msg;
use crate::library::Filter;
use crate::osk::Key;
use crate::settings::{Avatar, Mode, Tint};
use crate::setup::Step;

/// Um retrato do estado, so com o que decide o efeito de um botao.
#[derive(Debug, Clone, Copy)]
pub struct Ctx<'a> {
    pub login: bool,
    pub view: View,
    pub launcher_detail: bool,
    pub dialog: Option<&'a Dialog>,
    pub band: Option<&'a BandKind>,
    /// Ha um jogo aberto por nos, e a janela "Em jogo" a frente.
    pub playing: bool,
    pub playing_shown: bool,
    pub query_empty: bool,
    pub input_empty: bool,
    pub focus: &'a str,
    /// Acao do alvo com o foco e se esta desativado.
    pub target: Option<(&'a Action, bool)>,
    pub section: Section,
    pub filter: Filter,
    pub grid: bool,
    pub tint: Tint,
    pub mode: Mode,
    pub avatar: Avatar,
    /// Na configuracao, a escolha de fechar para a bandeja.
    pub closing: bool,
    pub hero: Option<&'a str>,
    /// Quantos jogos recentes ha (a faixa mostra dois de cada vez).
    pub recent: usize,
    /// Mostram-se teclas (e nao botoes do controle).
    pub keys: bool,
    /// A seccao em que se esta.
    pub hub: Hub,
    /// Passo da configuracao inicial, e se e uma repeticao.
    pub setup: Option<(Step, bool)>,
    /// O teclado no ecra esta aberto.
    pub osk: bool,
    /// Quem manda e o controle.
    pub pad: bool,
    /// A palavra escrita no botao com o foco.
    pub label: Option<&'static str>,
    /// As palavras dos botoes que aceitam e que desistem, quando ha esses botoes.
    pub commit: Option<&'static str>,
    pub cancel: Option<&'static str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Back {
    None,
    CancelBand,
    /// So no teclado: o Esc apaga primeiro o que esta escrito.
    ClearField,
    CloseDialog,
    StopPlaying,
    ToTabs,
    LauncherList,
    ClearQuery,
    Home,
    CancelKeyboard,
    Setup,
}

pub fn back(c: &Ctx) -> Back {
    if c.band == Some(&BandKind::Install) {
        // A meio da troca do programa ja nao se desiste.
        Back::None
    } else if c.band.is_some() {
        Back::CancelBand
    } else if c.osk {
        Back::CancelKeyboard
    } else if c.dialog.is_some() {
        if c.keys && !c.input_empty && c.dialog.is_some_and(Dialog::has_input) {
            Back::ClearField
        } else {
            Back::CloseDialog
        }
    } else if c.playing {
        Back::StopPlaying
    } else if c.login {
        Back::None
    } else if let Some((step, replay)) = c.setup {
        if c.keys && step == Step::Name && !c.input_empty {
            Back::ClearField
        } else if step == Step::Language && !replay {
            Back::None
        } else {
            Back::Setup
        }
    } else if c.view == View::Ajustes
        && ["set:", "kb:", "av:"]
            .iter()
            .any(|p| c.focus.starts_with(p))
    {
        Back::ToTabs
    } else if c.view == View::Inicio {
        Back::None
    } else if c.view == View::Launchers && c.launcher_detail {
        Back::LauncherList
    } else if c.view == View::Biblioteca && !c.query_empty {
        Back::ClearQuery
    } else {
        Back::Home
    }
}

fn overlay(c: &Ctx) -> bool {
    c.band.is_some() || c.dialog.is_some() || c.playing_shown
}

/// O jogo cujos detalhes o X abre.
pub fn details(c: &Ctx) -> Option<String> {
    // Na faixa dos avisos o mesmo botao dispensa o aviso.
    if overlay(c) || c.login || c.setup.is_some() || dismiss(c) {
        return None;
    }
    c.focus.strip_prefix("g:").or(c.hero).map(String::from)
}

pub fn search(c: &Ctx) -> bool {
    !overlay(c) && !c.login && c.setup.is_none()
}

/// "Dispensar" tem um aviso debaixo do foco.
pub fn dismiss(c: &Ctx) -> bool {
    if c.band.is_some() || c.playing_shown || c.osk || c.login || c.setup.is_some() {
        return false;
    }
    match c.dialog {
        Some(Dialog::Notices) => c.focus.starts_with("ntx:"),
        Some(_) => false,
        None => c.view == View::Inicio && c.focus.starts_with("tk"),
    }
}

/// O foco esta num campo onde se escreve.
fn on_field(c: &Ctx) -> bool {
    match c.dialog {
        Some(Dialog::GameForm { .. }) => Field::from_key(c.focus).is_some(),
        _ => c.focus == "field" && text(c),
    }
}

/// Ha um campo de texto?
fn text(c: &Ctx) -> bool {
    match c.dialog {
        Some(Dialog::GameForm { .. }) => c.osk || Field::from_key(c.focus).is_some(),
        Some(d) => d.has_input(),
        None => matches!(c.setup, Some((Step::Name, _))),
    }
}

/// Mudar de seccao: em todos os ecras depois da entrada, mesmo com uma janela por
/// cima. So no teclado, com o campo focado, Q e E sao letras.
pub fn section(c: &Ctx) -> bool {
    !c.login
        && c.setup.is_none()
        && c.band.is_none()
        && !c.playing_shown
        && !(c.keys && on_field(c))
}

/// O ecra tem abas do lado.
pub fn tabs(c: &Ctx) -> bool {
    search(c) && matches!(c.view, View::Biblioteca | View::Ajustes)
}

/// Esquerda e direita mudam o valor do alvo (em vez de mover o foco).
pub fn change(c: &Ctx) -> bool {
    c.band.is_none()
        && matches!(
            c.target,
            Some((Action::Cycle(_) | Action::Slide(_) | Action::Volume(_), _))
        )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    None,
    SkipBand,
    Commit,
    /// Abrir o teclado no ecra.
    Keyboard,
    Activate,
}

pub fn confirm(c: &Ctx) -> Confirm {
    // Na procura da configuracao, confirmar passa a espera; cancelar e com "voltar".
    if c.band == Some(&BandKind::Setup) && !c.osk && c.dialog.is_none() {
        Confirm::SkipBand
    } else if let Some(BandKind::Login | BandKind::Launch | BandKind::Setup) = c.band
        && c.focus != "bcancel"
    {
        Confirm::SkipBand
    } else if c.band.is_none() && !c.osk && on_field(c) {
        if c.pad {
            Confirm::Keyboard
        } else {
            Confirm::Commit
        }
    } else if matches!(c.target, Some((_, false))) && word(c).is_some() {
        Confirm::Activate
    } else {
        Confirm::None
    }
}

/// A palavra para o que confirmar faz no alvo; `None` se nao fizer nada que se veja.
fn word(c: &Ctx) -> Option<&'static str> {
    let (action, disabled) = c.target?;
    if disabled {
        return None;
    }
    let generic = match action {
        Action::None | Action::Slide(_) => return None,
        Action::Enter => msg::enter(),
        Action::Update => msg::open(),
        Action::CheckUpdate => msg::check_update(),
        Action::LoginSettings | Action::Notices => msg::open(),
        Action::Dismiss(_) => msg::dismiss(),
        Action::DismissAll => msg::clear(),
        Action::AddGame => msg::add(),
        Action::EditGame(_) => msg::edit(),
        Action::RemoveGame(_) | Action::RemoveCover => msg::remove(),
        Action::BrowseProgram | Action::BrowseCover => msg::open(),
        Action::SubmitGame => msg::confirm(),
        Action::Field(_) => msg::write(),
        Action::Rename(_) => msg::rename(),
        Action::OriginalName(_) => msg::restore(),
        Action::Launcher(_) | Action::LauncherGames(_) | Action::OpenAvatar => msg::open(),
        Action::ToggleMute | Action::Volume(_) => msg::sound(),
        Action::Go(View::Inicio) if c.view == View::Inicio => return None,
        Action::Go(v) if *v != View::Inicio && *v == c.view && !c.launcher_detail => return None,
        Action::Go(_) | Action::Library(_) => msg::select(),
        Action::Back => {
            if back(c) == Back::None {
                return None;
            }
            msg::back()
        }
        Action::Quit => msg::quit(),
        Action::Layout { grid } if *grid == c.grid => return None,
        Action::SetFilter(f) if *f == c.filter && c.query_empty => return None,
        Action::Section(s) if *s == c.section => return None,
        Action::Layout { .. } | Action::SetFilter(_) | Action::Section(_) => msg::select(),
        Action::SortStep => msg::sort(),
        Action::Search => msg::search(),
        Action::RecentPage(_) if c.recent <= 2 => return None,
        Action::RecentPage(_) | Action::Tick => msg::next_item(),
        Action::Details(_) => msg::details(),
        Action::Play(_) if c.playing => return None,
        Action::Play(_) => msg::play(),
        Action::Feature(k) if c.hero == Some(k.as_str()) => return None,
        Action::Feature(_) => msg::select(),
        Action::PickLang(l) if *l == crate::i18n::lang() => msg::advance(),
        Action::PickLang(_) => msg::select(),
        Action::Pick(t) if *t == c.tint => match c.setup {
            Some(_) => msg::advance(),
            None => return None,
        },
        Action::PickMode(m) if *m == c.mode => msg::advance(),
        Action::PickMode(_) => msg::select(),
        Action::PickClosing(tray) if *tray == c.closing => msg::advance(),
        Action::PickClosing(_) => msg::select(),
        Action::PickAvatar(a) if *a == c.avatar => match c.setup {
            Some(_) => msg::advance(),
            None => return None,
        },
        Action::Pick(_) | Action::PickAvatar(_) => msg::select(),
        Action::Cycle(_)
        | Action::CycleLauncher(_)
        | Action::ToggleFavorite(_)
        | Action::ToggleHidden(_) => msg::change(),
        Action::Rescan => msg::scan_verb(),
        Action::ResetSettings => msg::restore(),
        Action::EditName => msg::edit(),
        Action::CloseDialog => match c.dialog {
            Some(Dialog::Details(_) | Dialog::Notices | Dialog::Message(_)) => msg::close(),
            _ => msg::confirm(),
        },
        Action::Ok => msg::confirm(),
        Action::Confirm => msg::confirm(),
        Action::CancelBand => msg::cancel(),
        Action::StopSession => msg::stop(),
        Action::Hub(Hub::Search) if c.dialog.is_none() => msg::search(),
        Action::Hub(h) if *h == c.hub && !c.launcher_detail => return None,
        Action::Hub(_) => msg::select(),
        Action::ShowLauncher(_) | Action::SetupToggle(_) => msg::change(),
        Action::Setup => msg::open(),
        Action::SetupNext => next_word(c),
        Action::SetupBack => match c.setup {
            Some((Step::Language, _)) => msg::cancel(),
            _ => msg::back(),
        },
        Action::SetupScan => msg::scan_verb(),
        Action::Key(Key::Char(_) | Key::Space) => msg::type_verb(),
        Action::Key(Key::Erase) => msg::erase(),
        Action::Key(Key::Shift) => msg::shift(),
        Action::Key(Key::Page) => msg::accents(),
        Action::Key(Key::Ok) => msg::confirm(),
    };
    // Num botao, a dica usa a palavra dele.
    Some(c.label.unwrap_or(generic))
}

fn next_word(c: &Ctx) -> &'static str {
    match c.setup {
        Some((Step::Launchers, _)) => msg::enter(),
        _ => msg::advance(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    Confirm,
    Back,
    Details,
    /// Dispensar o aviso debaixo do foco (o mesmo botao dos detalhes).
    Dismiss,
    Search,
    Section,
    Change,
    Tab,
    Erase,
    Space,
    /// Start: confirmar o teclado, ou avancar na configuracao.
    Ok,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hint {
    pub cmd: Cmd,
    pub word: &'static str,
}

/// No maximo tantas dicas.
pub const MOST: usize = 6;

/// As dicas, da mais importante para a menos.
pub fn hints(c: &Ctx) -> Vec<Hint> {
    let mut out = Vec::new();
    let mut add = |cmd, word| out.push(Hint { cmd, word });
    let changes = change(c);
    if changes {
        add(Cmd::Change, msg::change());
    }
    // Numa linha de valor, confirmar faz o mesmo que a direita.
    let cycles = matches!(c.target, Some((Action::Cycle(_), _)));
    let confirmed = match confirm(c) {
        Confirm::None => None,
        // Passar a espera nao tem botao: nao se anuncia.
        Confirm::SkipBand => None,
        Confirm::Keyboard => Some(msg::write()),
        Confirm::Commit => Some(c.commit.unwrap_or_else(|| match c.dialog {
            None => msg::advance(),
            Some(Dialog::Search { .. }) => msg::search(),
            Some(_) => msg::confirm(),
        })),
        Confirm::Activate if changes && cycles => None,
        Confirm::Activate => word(c),
    };
    if let Some(w) = confirmed {
        add(Cmd::Confirm, w);
    }
    let backs = match back(c) {
        Back::None => None,
        Back::CancelBand => Some(c.cancel.unwrap_or_else(msg::cancel)),
        Back::ClearField => Some(msg::clear()),
        Back::CloseDialog => Some(c.cancel.unwrap_or_else(|| match c.dialog {
            Some(Dialog::Details(_) | Dialog::Notices) => msg::back(),
            Some(Dialog::Message(_)) => msg::close(),
            _ => msg::cancel(),
        })),
        Back::StopPlaying => Some(msg::stop()),
        Back::CancelKeyboard => Some(msg::cancel()),
        Back::Setup if matches!(c.setup, Some((Step::Language, _))) => Some(msg::cancel()),
        _ => Some(msg::back()),
    };
    // A mesma palavra duas vezes e ruido.
    if let Some(w) = backs
        && confirmed != Some(w)
    {
        add(Cmd::Back, w);
    }
    let shelf = matches!(c.view, View::Inicio | View::Biblioteca);
    if let Some(key) = details(c)
        && shelf
        && (c.focus.starts_with("g:") || c.view == View::Inicio && !c.focus.starts_with("tk"))
        && !matches!(c.target, Some((Action::Details(k), _)) if *k == key)
        && confirmed != Some(msg::details())
    {
        add(Cmd::Details, msg::details());
    }
    if dismiss(c) && !matches!(c.target, Some((Action::Dismiss(_), _))) {
        add(Cmd::Dismiss, msg::dismiss());
    }
    if c.osk {
        add(Cmd::Erase, msg::erase());
        add(Cmd::Space, msg::space());
        add(Cmd::Ok, msg::ok());
    }
    if c.pad
        && !c.osk
        && c.dialog.is_none()
        && c.band.is_none()
        && matches!(c.setup, Some((s, _)) if s != Step::Scan)
        && confirmed != Some(next_word(c))
    {
        add(Cmd::Ok, next_word(c));
    }
    if search(c)
        && c.view != View::Ajustes
        && c.hub != Hub::Search
        && !matches!(
            c.target,
            Some((Action::Search | Action::Hub(Hub::Search), _))
        )
    {
        add(Cmd::Search, msg::search());
    }
    if tabs(c) {
        add(Cmd::Tab, msg::tab_hint());
    }
    // Com uma janela por cima, mudar de seccao continua a funcionar, mas nao se
    // anuncia: a busca e ela propria uma seccao.
    if section(c) && matches!(c.dialog, None | Some(Dialog::Search { .. })) {
        add(Cmd::Section, msg::section_hint());
    }
    out.truncate(MOST);
    out
}

/// Quantas dicas (das primeiras) cabem em `room`.
pub fn fit(widths: &[f32], gap: f32, room: f32) -> usize {
    let mut used = 0.0;
    widths
        .iter()
        .enumerate()
        .take_while(|(i, w)| {
            used += **w + if *i > 0 { gap } else { 0.0 };
            used <= room
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Setting;

    fn base<'a>() -> Ctx<'a> {
        Ctx {
            login: false,
            view: View::Inicio,
            launcher_detail: false,
            dialog: None,
            band: None,
            playing: false,
            playing_shown: false,
            query_empty: true,
            input_empty: true,
            focus: "nav:biblioteca",
            target: None,
            section: Section::Geral,
            filter: Filter::All,
            grid: false,
            tint: Tint::default(),
            mode: Mode::default(),
            avatar: Avatar::default(),
            closing: true,
            hero: Some("hades"),
            label: None,
            commit: None,
            cancel: None,
            recent: 8,
            keys: false,
            hub: Hub::Home,
            setup: None,
            osk: false,
            pad: false,
        }
    }

    fn words(c: &Ctx) -> Vec<(Cmd, &'static str)> {
        hints(c).into_iter().map(|h| (h.cmd, h.word)).collect()
    }

    #[test]
    fn every_hint_has_an_effect_in_every_state() {
        let dialogs = [
            Dialog::Details("hades".into()),
            Dialog::Search {
                previous: String::new(),
                filter: Filter::All,
                from: View::Inicio,
            },
            Dialog::Name,
            Dialog::Quit,
            Dialog::StopSession,
            Dialog::Message("x".into()),
            Dialog::Notices,
            Dialog::Reset,
            Dialog::GameForm { editing: None },
            Dialog::Rename("hades".into()),
            Dialog::RemoveGame("hades".into()),
            Dialog::MissingGame("hades".into()),
        ];
        let bands = [
            BandKind::Login,
            BandKind::Rescan,
            BandKind::Launch,
            BandKind::Setup,
        ];
        let actions = [
            Action::None,
            Action::Slide(Setting::Scale),
            Action::Cycle(Setting::Mode),
            Action::Go(View::Inicio),
            Action::Back,
            Action::Details("hades".into()),
            Action::Section(Section::Geral),
            Action::PickAvatar(Avatar::default()),
            Action::Confirm,
            Action::Ok,
            Action::Hub(Hub::Search),
            Action::SetupNext,
            Action::Key(Key::Ok),
            Action::Dismiss("found:8".into()),
            Action::DismissAll,
            Action::AddGame,
            Action::Field(Field::Path),
            Action::SubmitGame,
            Action::Rename("hades".into()),
        ];
        let setups = [
            None,
            Some((Step::Name, false)),
            Some((Step::Name, true)),
            Some((Step::Avatar, false)),
            Some((Step::Scan, false)),
            Some((Step::Launchers, false)),
        ];
        let focuses = [
            "g:hades", "set:Mode", "av:orbe", "field", "bcancel", "tktext", "ntx:0", "add:path",
            "x",
        ];
        let mut states = 0;
        for login in [false, true] {
            for view in View::ALL {
                for d in std::iter::once(None).chain(dialogs.iter().map(Some)) {
                    for b in std::iter::once(None).chain(bands.iter().map(Some)) {
                        for a in &actions {
                            for focus in focuses {
                                for bits in 0..32 {
                                    let setup = setups[(states + bits) % setups.len()];
                                    let c = Ctx {
                                        setup,
                                        osk: bits & 16 != 0 && bits & 2 == 0,
                                        pad: bits & 2 == 0,
                                        login,
                                        view,
                                        dialog: d,
                                        band: b,
                                        focus,
                                        target: Some((a, bits & 1 != 0)),
                                        keys: bits & 2 != 0,
                                        input_empty: bits & 4 != 0,
                                        ..base()
                                    };
                                    let h = hints(&c);
                                    assert!(h.len() <= MOST);
                                    for hint in h {
                                        let ok = match hint.cmd {
                                            Cmd::Confirm => confirm(&c) != Confirm::None,
                                            Cmd::Back => back(&c) != Back::None,
                                            Cmd::Details => details(&c).is_some(),
                                            Cmd::Dismiss => dismiss(&c),
                                            Cmd::Search => search(&c),
                                            Cmd::Section => section(&c),
                                            Cmd::Change => change(&c),
                                            Cmd::Tab => tabs(&c),
                                            Cmd::Erase | Cmd::Space => c.osk,
                                            Cmd::Ok => c.osk || c.setup.is_some(),
                                        };
                                        assert!(ok, "{hint:?} {c:?}");
                                    }
                                    states += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(states > 10_000);
    }

    #[test]
    fn a_notice_under_the_focus_can_be_dismissed() {
        let next = Action::Tick;
        let ticker = Ctx {
            focus: "tktext",
            target: Some((&next, false)),
            ..base()
        };
        assert!(words(&ticker).contains(&(Cmd::Dismiss, "Dispensar")));
        assert_eq!(details(&ticker), None);
        let window = Ctx {
            dialog: Some(&Dialog::Notices),
            focus: "ntx:0",
            ..base()
        };
        assert!(dismiss(&window));
        assert!(!dismiss(&base()));
        // Sobre o proprio "✕" o confirmar ja o diz: nao se repete.
        let x = Action::Dismiss("scan".into());
        let on_x = Ctx {
            focus: "tkx",
            target: Some((&x, false)),
            ..base()
        };
        assert!(!words(&on_x).iter().any(|w| w.0 == Cmd::Dismiss));
        assert!(words(&on_x).contains(&(Cmd::Confirm, "Dispensar")));
    }

    #[test]
    fn the_add_window_fields_behave_as_text() {
        let dialog = Dialog::GameForm { editing: None };
        let field = Action::Field(Field::Path);
        let form = Ctx {
            dialog: Some(&dialog),
            focus: "add:path",
            target: Some((&field, false)),
            keys: true,
            input_empty: false,
            ..base()
        };
        // O Esc e "Cancelar", com ou sem texto escrito; Q e E sao letras.
        assert_eq!(back(&form), Back::CloseDialog);
        assert!(!section(&form));
    }

    #[test]
    fn the_usual_screens() {
        let go = Action::Go(View::Biblioteca);
        let home = Ctx {
            target: Some((&go, false)),
            ..base()
        };
        assert_eq!(
            words(&home),
            [
                (Cmd::Confirm, "Selecionar"),
                (Cmd::Details, "Detalhes"),
                (Cmd::Search, "Buscar"),
                (Cmd::Section, "Seção"),
            ]
        );
        let details_of = Action::Details("hades".into());
        let library = Ctx {
            view: View::Biblioteca,
            focus: "g:hades",
            target: Some((&details_of, false)),
            ..base()
        };
        assert_eq!(
            words(&library),
            [
                (Cmd::Confirm, "Detalhes"),
                (Cmd::Back, "Voltar"),
                (Cmd::Search, "Buscar"),
                (Cmd::Tab, "Aba"),
                (Cmd::Section, "Seção"),
            ]
        );
        let cycle = Action::Cycle(Setting::Mode);
        let row = Ctx {
            view: View::Ajustes,
            focus: "set:Mode",
            target: Some((&cycle, false)),
            ..base()
        };
        assert_eq!(
            words(&row),
            [
                (Cmd::Change, "Mudar"),
                (Cmd::Back, "Voltar"),
                (Cmd::Tab, "Aba"),
                (Cmd::Section, "Seção")
            ]
        );
        let login = Action::Enter;
        let first = Ctx {
            login: true,
            focus: "lg:entrar",
            target: Some((&login, false)),
            ..base()
        };
        assert_eq!(words(&first), [(Cmd::Confirm, "Entrar")]);
    }

    #[test]
    fn dialogs_replace_the_hints_behind() {
        let search = Dialog::Search {
            previous: String::new(),
            filter: Filter::All,
            from: View::Inicio,
        };
        let ok = Action::Ok;
        let typing = Ctx {
            dialog: Some(&search),
            focus: "field",
            target: Some((&ok, false)),
            input_empty: false,
            keys: true,
            ..base()
        };
        assert_eq!(
            words(&typing),
            [(Cmd::Confirm, "Buscar"), (Cmd::Back, "Limpar")]
        );
        let pad = Ctx {
            keys: false,
            pad: true,
            ..typing
        };
        assert_eq!(
            words(&pad),
            [
                (Cmd::Confirm, "Escrever"),
                (Cmd::Back, "Cancelar"),
                (Cmd::Section, "Seção")
            ]
        );
        let quit = Dialog::Quit;
        let yes = Action::Confirm;
        let balloon = Ctx {
            dialog: Some(&quit),
            focus: "dlg:sim",
            target: Some((&yes, false)),
            ..base()
        };
        // Com um balao aberto nao se anuncia a seccao (mas continua a mudar).
        assert_eq!(
            words(&balloon),
            [(Cmd::Confirm, "Confirmar"), (Cmd::Back, "Cancelar")]
        );
        assert!(section(&balloon));
        // Num botao, a dica leva a palavra dele, tambem a que desiste.
        let ficar = Ctx {
            label: Some("Sair"),
            cancel: Some("Ficar"),
            ..balloon
        };
        assert_eq!(
            words(&ficar),
            [(Cmd::Confirm, "Sair"), (Cmd::Back, "Ficar")]
        );
    }

    #[test]
    fn the_least_relevant_drop_first() {
        let w = [100.0, 80.0, 60.0];
        assert_eq!(fit(&w, 10.0, 260.0), 3);
        assert_eq!(fit(&w, 10.0, 259.0), 2);
        assert_eq!(fit(&w, 10.0, 99.0), 0);
    }

    #[test]
    fn keyboard_and_setup_hints() {
        let ok = Action::Ok;
        let name = Ctx {
            setup: Some((Step::Name, false)),
            focus: "field",
            target: Some((&ok, false)),
            pad: true,
            ..base()
        };
        assert_eq!(
            words(&name),
            [
                (Cmd::Confirm, "Escrever"),
                (Cmd::Back, "Voltar"),
                (Cmd::Ok, "Avançar")
            ]
        );
        let key = Action::Key(Key::Char('a'));
        let typing = Ctx {
            osk: true,
            focus: "osk:a",
            target: Some((&key, false)),
            ..name
        };
        assert_eq!(
            words(&typing),
            [
                (Cmd::Confirm, "Digitar"),
                (Cmd::Back, "Cancelar"),
                (Cmd::Erase, "Apagar"),
                (Cmd::Space, "Espaço"),
                (Cmd::Ok, "OK"),
            ]
        );
    }
}

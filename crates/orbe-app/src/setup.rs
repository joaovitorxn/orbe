//! Configuracao inicial: quando aparece, o que se escolhe e o que se grava no fim.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use orbe_core::{LauncherId, Library};

use crate::data::Persist;
use crate::i18n::{self};
use crate::i18n::{Choice, strings as msg};
use crate::settings::{Avatar, DEFAULT_NAME, Mode, Settings, Tint};

/// "1": feita (ou dados anteriores); "0": por fazer.
pub const DONE: &str = "onboarded";

pub type Reads = Arc<Mutex<Vec<(LauncherId, Instant)>>>;

/// So numa base de dados sem nada gravado. A resposta fica logo gravada, para uma
/// configuracao interrompida voltar ao principio mesmo que algo se grave entretanto.
pub fn needed(persist: &Persist) -> bool {
    match persist.setting(DONE).as_deref() {
        Some("1") => false,
        Some(_) => true,
        None => {
            let fresh = !persist.has_settings();
            persist.set_setting(DONE, if fresh { "0" } else { "1" });
            fresh
        }
    }
}

/// Grava o idioma numa base de dados que ainda nao o diz. A pergunta "ja se
/// usava?" faz-se antes de `needed` gravar, e `needed` antes do idioma, para uma
/// base de dados nova continuar a pedir a configuracao.
pub fn remember_language(persist: &Persist) {
    let used = persist.has_settings();
    needed(persist);
    let stored = persist.setting(i18n::KEY);
    if let Some(choice) = i18n::initial(stored.as_deref(), used) {
        persist.set_setting(i18n::KEY, choice.id());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Language,
    Name,
    Avatar,
    Theme,
    /// O que faz fechar a janela.
    Closing,
    Scan,
    Launchers,
}

impl Step {
    pub const ALL: [Step; 7] = [
        Step::Language,
        Step::Name,
        Step::Avatar,
        Step::Theme,
        Step::Closing,
        Step::Scan,
        Step::Launchers,
    ];

    pub fn index(self) -> usize {
        Step::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }

    /// O passo seguinte; com os launchers ja lidos nao se volta a procurar.
    /// `None`: terminar (a procura avanca sozinha).
    pub fn next(self, scanned: bool) -> Option<Step> {
        match self {
            Step::Language => Some(Step::Name),
            Step::Name => Some(Step::Avatar),
            Step::Avatar => Some(Step::Theme),
            Step::Theme => Some(Step::Closing),
            Step::Closing if scanned => Some(Step::Launchers),
            Step::Closing => Some(Step::Scan),
            Step::Scan | Step::Launchers => None,
        }
    }

    /// O passo anterior; `None`: o primeiro.
    pub fn prev(self) -> Option<Step> {
        match self {
            Step::Language => None,
            Step::Name => Some(Step::Language),
            Step::Avatar => Some(Step::Name),
            Step::Theme => Some(Step::Avatar),
            Step::Closing => Some(Step::Theme),
            Step::Scan | Step::Launchers => Some(Step::Closing),
        }
    }
}

/// O rascunho: nada disto conta ate ao "Entrar".
pub struct Setup {
    pub step: Step,
    pub name: String,
    pub avatar: Avatar,
    /// Fechar a janela: ficar na bandeja ou sair.
    pub close_to_tray: bool,
    pub off: Vec<LauncherId>,
    pub library: Option<Library>,
    /// Aberta pelos ajustes: pode cancelar-se.
    pub replay: bool,
    /// Launchers ja lidos na procura a decorrer, e quando.
    pub done: Reads,
    /// Quando chegou o resultado da procura.
    pub arrived: Option<Instant>,
    /// O tema e o modo de antes: o que se escolhe ve-se logo, mas so conta no fim.
    pub before: (Tint, Mode),
    /// O idioma de antes, pela mesma razao.
    pub before_language: Choice,
    pub pending: bool,
    /// So a resposta da procura mais recente conta.
    pub scan: u32,
    /// A rolagem dos ajustes, para voltar ao mesmo sitio.
    pub scroll: f32,
}

impl Setup {
    pub fn new(settings: &Settings, replay: bool) -> Setup {
        Setup {
            step: Step::Language,
            name: if replay {
                settings.shown_name().into()
            } else {
                String::new()
            },
            avatar: settings.avatar,
            close_to_tray: settings.close_to_tray,
            off: settings.off.clone(),
            library: None,
            replay,
            done: Arc::default(),
            arrived: None,
            before: (settings.tint, settings.mode),
            before_language: settings.language,
            pending: false,
            scan: 0,
            scroll: 0.0,
        }
    }

    pub fn installed(&self) -> Vec<LauncherId> {
        self.library.as_ref().map_or_else(Vec::new, |l| {
            crate::library::present(&l.launchers, &l.games)
        })
    }

    pub fn games(&self, id: LauncherId) -> usize {
        self.library
            .iter()
            .flat_map(|l| &l.games)
            .fold(0, |n, g| n + usize::from(g.launcher == id))
    }

    pub fn toggle(&mut self, id: LauncherId) {
        if self.off.contains(&id) {
            self.off.retain(|&l| l != id);
        } else {
            self.off.push(id);
            self.off.sort();
        }
    }

    pub fn read(&self) -> Vec<(LauncherId, Instant)> {
        self.done.lock().map(|r| r.clone()).unwrap_or_default()
    }

    /// Cancelar: o idioma, o tema e o modo voltam a ser os de antes.
    pub fn restore(&self, settings: &mut Settings) {
        (settings.tint, settings.mode) = self.before;
        settings.language = self.before_language;
    }

    /// O que se grava ao terminar (o idioma, o tema e o modo ja estao nos ajustes).
    pub fn apply(&self, settings: &mut Settings) {
        let name = self.name.trim();
        settings.name = if name.is_empty() || name == msg::player() {
            DEFAULT_NAME.into()
        } else {
            name.chars().take(crate::osk::LIMIT).collect()
        };
        settings.avatar = self.avatar;
        settings.close_to_tray = self.close_to_tray;
        settings.off = self.off.clone();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_database_follows_windows_and_still_asks() {
        let new = Persist::memory();
        remember_language(&new);
        remember_language(&new);
        assert!(needed(&new));
        assert_eq!(new.setting(i18n::KEY).as_deref(), Some("auto"));

        let old = Persist::memory();
        old.set_setting("name", "Ana");
        remember_language(&old);
        assert!(!needed(&old));
        assert_eq!(old.setting(i18n::KEY).as_deref(), Some("pt-BR"));
    }

    #[test]
    fn only_a_fresh_or_interrupted_database_asks() {
        let fresh = Persist::memory();
        assert!(needed(&fresh));
        // Fechou a meio, mesmo depois de algo se ter gravado: volta a aparecer.
        fresh.set_setting("music", "0");
        assert!(needed(&fresh));
        fresh.set_setting(DONE, "1");
        assert!(!needed(&fresh));

        let existing = Persist::memory();
        existing.set_setting("last_counts", "3 19");
        assert!(!needed(&existing));
        assert!(!needed(&existing));
    }

    #[test]
    fn steps_in_order_both_ways() {
        assert_eq!(Step::Language.next(false), Some(Step::Name));
        assert_eq!(Step::Language.prev(), None);
        let mut s = Step::Name;
        for want in [Step::Avatar, Step::Theme, Step::Closing, Step::Scan] {
            s = s.next(false).unwrap();
            assert_eq!(s, want);
        }
        assert_eq!(Step::Theme.next(true), Some(Step::Closing));
        assert_eq!(Step::Closing.next(true), Some(Step::Launchers));
        assert_eq!(Step::Launchers.next(true), None);
        assert_eq!(Step::Launchers.prev(), Some(Step::Closing));
        assert_eq!(Step::Scan.prev(), Some(Step::Closing));
        assert_eq!(Step::Closing.prev(), Some(Step::Theme));
        assert_eq!(Step::Theme.prev(), Some(Step::Avatar));
        assert_eq!(Step::Avatar.prev(), Some(Step::Name));
        assert_eq!(Step::Name.prev(), Some(Step::Language));
        assert_eq!(Step::ALL.map(Step::index), [0, 1, 2, 3, 4, 5, 6]);
    }

    #[test]
    fn the_theme_is_kept_at_the_end_or_put_back() {
        let mut settings = Settings {
            tint: Tint::Lagoon,
            mode: Mode::Auto,
            ..Settings::default()
        };
        let draft = Setup::new(&settings, true);
        (settings.tint, settings.mode) = (Tint::Dusk, Mode::Dark);
        let mut kept = settings.clone();
        draft.apply(&mut kept);
        assert_eq!((kept.tint, kept.mode), (Tint::Dusk, Mode::Dark));
        draft.restore(&mut settings);
        assert_eq!((settings.tint, settings.mode), (Tint::Lagoon, Mode::Auto));
    }

    #[test]
    fn the_closing_choice_starts_at_the_current_one_and_waits_for_the_end() {
        assert!(Setup::new(&Settings::default(), false).close_to_tray);
        let settings = Settings {
            close_to_tray: false,
            ..Settings::default()
        };
        let mut draft = Setup::new(&settings, true);
        assert!(!draft.close_to_tray);
        draft.close_to_tray = true;
        let mut cancelled = settings.clone();
        draft.restore(&mut cancelled);
        assert!(!cancelled.close_to_tray);
        let mut kept = settings.clone();
        draft.apply(&mut kept);
        assert!(kept.close_to_tray);
    }

    #[test]
    fn a_draft_changes_nothing_until_applied() {
        let settings = Settings {
            name: "Ana".into(),
            ..Settings::default()
        };
        let before = settings.clone();
        let mut draft = Setup::new(&settings, true);
        assert_eq!(draft.name, "Ana");
        draft.name = "  ".into();
        draft.avatar = Avatar::Nave;
        draft.toggle(LauncherId::Epic);
        assert_eq!(settings, before);
        let mut after = settings.clone();
        draft.apply(&mut after);
        assert_eq!(after.name, "Jogador");
        assert_eq!(after.avatar, Avatar::Nave);
        assert!(!after.shows(LauncherId::Epic) && after.shows(LauncherId::Xbox));
        assert!(Setup::new(&Settings::default(), false).name.is_empty());
    }
}

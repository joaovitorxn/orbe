//! Camada fina entre a interface e o nucleo, com uma fonte de demonstracao
//! (`--demo`) que nunca toca nos launchers nem na base de dados do utilizador.
//! As capas verdadeiras da demonstracao sao lidas, se existirem, da cache de arte
//! do Steam deste computador; nao vao no executavel nem no repositorio.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::cover::DEMO_ICON;
use crate::i18n::strings as msg;
use orbe_core::{
    AddedGame, Art, Game, LaunchTarget, LauncherId, LauncherInfo, Library, Phrase, SessionEvent,
    Stats, Store, StoreError,
};

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[derive(Debug, Clone, Copy)]
pub enum Source {
    Real,
    Demo {
        /// Total de jogos inventados, para medir listas grandes.
        fake: usize,
        session_secs: u64,
    },
}

impl Source {
    pub fn is_demo(self) -> bool {
        matches!(self, Source::Demo { .. })
    }

    /// Bloqueia: chamar fora da thread da interface.
    pub fn scan(self) -> Library {
        self.scan_reporting(&|_| {})
    }

    /// `report` e chamado quando cada launcher acaba de ser lido.
    pub fn scan_reporting(self, report: &(dyn Fn(LauncherId) + Sync)) -> Library {
        match self {
            Source::Real => orbe_core::scan_reporting(report),
            Source::Demo { fake, .. } => {
                LauncherId::ALL.into_iter().for_each(report);
                // Os testes nao dependem de haver Steam.
                let cache = (!cfg!(test)).then(orbe_core::steam_art_cache).flatten();
                demo_library(fake, cache.as_deref())
            }
        }
    }

    pub fn launch(self, game: &Game) -> Result<(), String> {
        match self {
            Source::Real => orbe_core::launch(game).map_err(|e| {
                log::warn!("{e}");
                open_failed(game.launcher)
            }),
            // Na demonstracao nada e aberto.
            Source::Demo { .. } => Ok(()),
        }
    }

    pub fn track(self, game: &Game) -> Receiver<SessionEvent> {
        match self {
            Source::Real => orbe_core::track(game),
            Source::Demo { session_secs, .. } => demo_track(&game.name, session_secs),
        }
    }
}

/// O erro ao abrir, em palavras simples (o detalhe vai para o registo).
fn open_failed(launcher: LauncherId) -> String {
    if launcher == LauncherId::Added {
        return msg::open_failed_added().into();
    }
    msg::open_failed(crate::i18n::launcher(launcher, Phrase::By))
}

fn demo_track(name: &str, secs: u64) -> Receiver<SessionEvent> {
    let (tx, rx) = channel();
    let undetected = name == "Celeste";
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1200));
        if undetected {
            let _ = tx.send(SessionEvent::NotDetected);
            return;
        }
        let started = now_unix();
        if tx.send(SessionEvent::Started { at: started }).is_err() {
            return;
        }
        std::thread::sleep(Duration::from_secs(secs));
        let _ = tx.send(SessionEvent::Ended {
            started,
            seconds: secs,
        });
    });
    rx
}

// (capa, nome, launchers, GB, horas, dias desde a ultima sessao, hora)
type Demo = (
    &'static str,
    &'static str,
    &'static str,
    u64,
    f64,
    i64,
    (i64, i64),
);

const DEMO: [Demo; 26] = [
    ("hades", "Hades", "se", 15, 64.5, 5, (20, 15)),
    ("stardew", "Stardew Valley", "sx", 1, 182.2, 1, (18, 0)),
    ("hollow", "Hollow Knight", "sg", 9, 41.8, 3, (19, 5)),
    ("celeste", "Celeste", "s", 2, 17.3, 4, (16, 30)),
    ("witcher", "The Witcher 3", "segx", 50, 236.0, 2, (23, 10)),
    ("fortnite", "Fortnite", "e", 30, 96.4, 6, (18, 20)),
    ("alanwake", "Alan Wake 2", "e", 90, 0.0, 99, (0, 0)),
    ("rocket", "Rocket League", "e", 20, 58.1, 4, (21, 0)),
    ("forza", "Forza Horizon 5", "xs", 110, 73.9, 7, (20, 55)),
    ("halo", "Halo Infinite", "x", 48, 29.6, 15, (14, 45)),
    ("starfield", "Starfield", "x", 125, 0.0, 99, (0, 0)),
    ("sims4", "The Sims 4", "s", 35, 112.7, 9, (17, 35)),
    ("apex", "Apex Legends", "sa", 56, 44.0, 2, (20, 5)),
    (
        "mirage",
        "Assassin's Creed Mirage",
        "e",
        40,
        21.5,
        20,
        (15, 10),
    ),
    ("farcry6", "Far Cry 6", "e", 60, 3.2, 80, (13, 25)),
    ("diablo", "Diablo IV", "x", 90, 52.3, 6, (23, 50)),
    ("overwatch", "Overwatch 2", "b", 25, 88.8, 1, (15, 30)),
    ("dicey", "Dicey Dungeons", "s", 1, 6.4, 14, (12, 15)),
    ("hike", "A Short Hike", "e", 1, 4.1, 25, (11, 40)),
    // Sem capa: so o icone ("@nome", um desenho embutido), ou nada ("").
    ("@cometa", "Cyberpunk 2077", "g", 70, 33.0, 1, (22, 40)),
    ("@nave", "Battlefield 2042", "a", 100, 12.5, 9, (19, 10)),
    ("@planeta", "Anno 1800", "u", 60, 48.2, 8, (22, 30)),
    ("@cristal", "Hearthstone", "b", 8, 140.0, 6, (12, 0)),
    ("@disco", "Valorant", "r", 40, 210.4, 7, (23, 0)),
    ("@golfinho", "League of Legends", "r", 22, 512.0, 8, (20, 0)),
    ("", "Gwent", "g", 6, 9.1, 10, (10, 15)),
];

/// O numero no Steam dos jogos cuja arte verdadeira se procura na cache.
fn steam_appid(name: &str) -> Option<u32> {
    Some(match name {
        "Apex Legends" => 1_172_470,
        "Celeste" => 504_230,
        "Cyberpunk 2077" => 1_091_500,
        "Hades" => 1_145_360,
        "Hollow Knight" => 367_520,
        "Overwatch 2" => 2_357_570,
        "Rocket League" => 252_950,
        "Stardew Valley" => 413_150,
        "The Witcher 3" => 292_030,
        _ => return None,
    })
}

/// A arte de um jogo da demonstracao: a verdadeira, se a cache a tiver; senao o
/// desenho embutido (ou so o icone).
fn demo_art(art: &str, name: &str, cache: Option<&Path>) -> Art {
    if let Some((cache, appid)) = cache.zip(steam_appid(name)) {
        let real = orbe_core::steam_art(cache, appid);
        if real.wide.is_some() || real.hero.is_some() {
            return Art {
                wide: real.wide.clone().or_else(|| real.hero.clone()),
                hero: real.hero.or(real.wide),
                icon: real.icon,
                exe: None,
            };
        }
    }
    let cover =
        (!art.is_empty() && !art.starts_with('@')).then(|| PathBuf::from(format!("demo:{art}")));
    let icon = art.strip_prefix('@').map_or_else(
        || cover.clone(),
        |name| Some(PathBuf::from(format!("{DEMO_ICON}{name}"))),
    );
    Art {
        wide: cover.clone(),
        hero: cover,
        icon,
        exe: None,
    }
}

fn demo_library(fake: usize, cache: Option<&Path>) -> Library {
    let day = 86_400;
    let today = now_unix() / day * day;
    let mut games = Vec::new();
    let count = fake.max(DEMO.len());
    for n in 0..count {
        let (art, name, launchers, gb, hrs, days, (h, m)) = DEMO[n % DEMO.len()];
        let extra = n >= DEMO.len();
        let name = if extra {
            format!("{name} {}", n / DEMO.len() + 1)
        } else {
            name.to_string()
        };
        let found = demo_art(art, DEMO[n % DEMO.len()].1, cache);
        for c in launchers.chars() {
            let launcher = match c {
                's' => LauncherId::Steam,
                'e' => LauncherId::Epic,
                'x' => LauncherId::Xbox,
                'g' => LauncherId::Gog,
                'a' => LauncherId::Ea,
                'u' => LauncherId::Ubisoft,
                'b' => LauncherId::BattleNet,
                _ => LauncherId::Riot,
            };
            games.push(Game {
                id: format!("demo:{c}:{n}"),
                launcher,
                name: name.clone(),
                install_dir: PathBuf::new(),
                size_bytes: Some(gb << 30),
                last_played: (days < 99).then(|| today - days * day + h * 3600 + m * 60),
                launcher_minutes: Some((hrs * 60.0 / launchers.len() as f64).round() as u32),
                launch: LaunchTarget::Uri(format!("demo://{art}")),
                art: found.clone(),
            });
        }
    }
    Library {
        games,
        launchers: LauncherId::ALL
            .into_iter()
            .map(|id| LauncherInfo {
                id,
                installed: true,
                problems: Vec::new(),
            })
            .collect(),
    }
}

/// Favoritos, ocultos, sessoes e definicoes.
pub enum Persist {
    Db(Store),
    Mem(RefCell<Mem>),
}

#[derive(Default)]
pub struct Mem {
    added: Vec<AddedGame>,
    names: HashMap<String, String>,
    stats: HashMap<String, Stats>,
    settings: HashMap<String, String>,
    scan: Option<Library>,
}

impl Persist {
    /// Sem base de dados: nada fica gravado.
    pub fn memory() -> Persist {
        Persist::Mem(RefCell::default())
    }

    pub fn demo() -> Persist {
        let p = Persist::memory();
        {
            let id = "demo:s:0";
            p.set_favorite(id, true);
            p.set_setting(crate::setup::DONE, "1");
            p.set_setting(crate::i18n::KEY, "auto");
        }
        p
    }

    pub fn open(path: &std::path::Path) -> Result<Persist, StoreError> {
        Store::open(path).map(Persist::Db)
    }

    pub fn all_stats(&self) -> HashMap<String, Stats> {
        match self {
            Persist::Db(s) => s.all_stats().unwrap_or_else(|e| {
                log::warn!("{e}");
                HashMap::new()
            }),
            Persist::Mem(m) => m.borrow().stats.clone(),
        }
    }

    pub fn set_favorite(&self, id: &str, value: bool) {
        match self {
            Persist::Db(s) => report(s.set_favorite(id, value)),
            Persist::Mem(m) => m.borrow_mut().stats.entry(id.into()).or_default().favorite = value,
        }
    }

    pub fn set_hidden(&self, id: &str, value: bool) {
        match self {
            Persist::Db(s) => report(s.set_hidden(id, value)),
            Persist::Mem(m) => m.borrow_mut().stats.entry(id.into()).or_default().hidden = value,
        }
    }

    pub fn record_session(&self, id: &str, started: i64, seconds: u64) {
        match self {
            Persist::Db(s) => report(s.record_session(id, started, seconds)),
            Persist::Mem(m) => {
                let mut m = m.borrow_mut();
                let e = m.stats.entry(id.into()).or_default();
                e.seconds += seconds;
                e.sessions += 1;
                e.last_played = Some(started + seconds as i64);
            }
        }
    }

    pub fn setting(&self, key: &str) -> Option<String> {
        match self {
            Persist::Db(s) => s.setting(key).unwrap_or_else(|e| {
                log::warn!("{e}");
                None
            }),
            Persist::Mem(m) => m.borrow().settings.get(key).cloned(),
        }
    }

    /// Ha alguma definicao gravada? Na duvida (erro), sim.
    pub fn has_settings(&self) -> bool {
        match self {
            Persist::Db(s) => s.has_settings().unwrap_or_else(|e| {
                log::warn!("{e}");
                true
            }),
            Persist::Mem(m) => !m.borrow().settings.is_empty(),
        }
    }

    /// Guarda a ultima procura, para abrir sem procurar.
    pub fn save_scan(&self, library: &Library) {
        match self {
            Persist::Db(s) => report(s.save_scan(library)),
            Persist::Mem(m) => m.borrow_mut().scan = Some(library.clone()),
        }
    }

    pub fn load_scan(&self) -> Option<Library> {
        match self {
            Persist::Db(s) => s.load_scan().unwrap_or_else(|e| {
                log::warn!("{e}");
                None
            }),
            Persist::Mem(m) => m.borrow().scan.clone(),
        }
    }

    /// Os jogos juntados a mao.
    pub fn added_games(&self) -> Vec<AddedGame> {
        match self {
            Persist::Db(s) => s.added_games().unwrap_or_else(|e| {
                log::warn!("{e}");
                Vec::new()
            }),
            Persist::Mem(m) => m.borrow().added.clone(),
        }
    }

    pub fn put_added(&self, game: &AddedGame) {
        match self {
            Persist::Db(s) => report(s.put_added(game)),
            Persist::Mem(m) => {
                let mut m = m.borrow_mut();
                match m.added.iter_mut().find(|g| g.id == game.id) {
                    Some(old) => *old = game.clone(),
                    None => m.added.push(game.clone()),
                }
            }
        }
    }

    pub fn remove_added(&self, id: &str) {
        match self {
            Persist::Db(s) => report(s.remove_added(id)),
            Persist::Mem(m) => m.borrow_mut().added.retain(|g| g.id != id),
        }
    }

    /// Os nomes mudados, por jogo.
    pub fn names(&self) -> HashMap<String, String> {
        match self {
            Persist::Db(s) => s.names().unwrap_or_else(|e| {
                log::warn!("{e}");
                HashMap::new()
            }),
            Persist::Mem(m) => m.borrow().names.clone(),
        }
    }

    pub fn set_name(&self, id: &str, name: Option<&str>) {
        match self {
            Persist::Db(s) => report(s.set_name(id, name)),
            Persist::Mem(m) => {
                let names = &mut m.borrow_mut().names;
                match name {
                    Some(name) => names.insert(id.into(), name.into()),
                    None => names.remove(id),
                };
            }
        }
    }

    pub fn set_setting(&self, key: &str, value: &str) {
        match self {
            Persist::Db(s) => report(s.set_setting(key, value)),
            Persist::Mem(m) => {
                m.borrow_mut().settings.insert(key.into(), value.into());
            }
        }
    }
}

fn report<E: std::fmt::Display>(r: Result<(), E>) {
    if let Err(e) = r {
        log::warn!("{e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_has_all_eight_and_one_game_on_four() {
        let lib = demo_library(0, None);
        for id in LauncherId::ALL {
            assert!(lib.games.iter().any(|g| g.launcher == id), "{id:?}");
        }
        assert_eq!(
            lib.games
                .iter()
                .filter(|g| g.name == "The Witcher 3")
                .count(),
            4
        );
    }

    #[test]
    fn real_art_comes_from_the_cache_and_each_game_falls_back() {
        let root = std::env::temp_dir().join(format!("orbe-demo-art-{}", std::process::id()));
        let app = root.join("1145360");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("library_header.jpg"), "x").unwrap();
        std::fs::write(app.join("library_hero.jpg"), "x").unwrap();
        let lib = demo_library(0, Some(&root));
        let of = |name: &str| lib.games.iter().find(|g| g.name == name).unwrap();
        assert_eq!(of("Hades").art.wide, Some(app.join("library_header.jpg")));
        assert_eq!(of("Hades").art.hero, Some(app.join("library_hero.jpg")));
        // Sem ficheiros na cache, ou sem cache, fica o desenho.
        assert_eq!(of("Celeste").art.wide, Some("demo:celeste".into()));
        let none = demo_library(0, None);
        assert_eq!(none.games[0].art.hero, Some("demo:hades".into()));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_failed_launch_reads_in_plain_words() {
        assert_eq!(
            open_failed(LauncherId::BattleNet),
            "Não foi possível abrir pelo Battle.net."
        );
        assert_eq!(
            open_failed(LauncherId::Riot),
            "Não foi possível abrir pela Riot Games."
        );
    }
}

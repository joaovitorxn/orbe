//! Nucleo do Orbe: encontra os jogos instalados, abre-os, mede as sessoes
//! e guarda os dados do utilizador. So Windows.
mod added;
mod battlenet;
mod client;
mod ea;
mod epic;
mod gog;
mod launch;
mod legacy;
pub mod model;
mod picker;
mod registry;
mod riot;
mod steam;
mod store;
#[cfg(test)]
mod testutil;
mod track;
mod ubisoft;
pub mod update;
mod vdf;
mod win;
mod xbox;

use std::collections::HashSet;
use std::path::Path;

pub use added::{AddedGame, Refusal, Target, added_id, clean_path, default_name, inspect};
pub use launch::{LaunchError, launch};
pub use legacy::import_legacy;
pub use model::*;
pub use picker::pick_file;
pub use steam::{art_cache as steam_art_cache, find_art as steam_art};
pub use store::{Stats, Store, StoreError};
pub use track::{SessionEvent, track};
pub use win::split_arguments;

/// Resultado de um launcher.
#[derive(Debug, Default)]
struct Scan {
    installed: bool,
    games: Vec<Game>,
    problems: Vec<Problem>,
}

type Source = (LauncherId, fn() -> Scan);

const SOURCES: [Source; 8] = [
    (LauncherId::Steam, steam::scan),
    (LauncherId::Epic, epic::scan),
    (LauncherId::Xbox, xbox::scan),
    (LauncherId::Gog, gog::scan),
    (LauncherId::Ea, ea::scan),
    (LauncherId::Ubisoft, ubisoft::scan),
    (LauncherId::BattleNet, battlenet::scan),
    (LauncherId::Riot, riot::scan),
];

/// Le todos os launchers. Bloqueia: chame fora da thread da interface.
pub fn scan() -> Library {
    scan_from(&SOURCES, &|_| {})
}

/// Como `scan`, avisando quando cada launcher acaba de ser lido (de outra thread).
pub fn scan_reporting(report: &(dyn Fn(LauncherId) + Sync)) -> Library {
    scan_from(&SOURCES, report)
}

/// Cada fonte corre na sua thread, para uma falha nao esconder as outras.
fn scan_from(sources: &[Source], report: &(dyn Fn(LauncherId) + Sync)) -> Library {
    let scans: Vec<(LauncherId, Scan)> = std::thread::scope(|scope| {
        let handles: Vec<_> = sources
            .iter()
            .map(|&(id, source)| {
                let read = move || {
                    // Avisa tambem se a leitura falhar.
                    let scan = std::panic::catch_unwind(source);
                    report(id);
                    scan.unwrap_or_else(|e| std::panic::resume_unwind(e))
                };
                (id, scope.spawn(read))
            })
            .collect();
        handles
            .into_iter()
            .map(|(id, handle)| {
                let scan = handle.join().unwrap_or_else(|_| Scan {
                    installed: true,
                    games: Vec::new(),
                    problems: vec![Problem::ScanFailed],
                });
                (id, scan)
            })
            .collect()
    });

    let mut library = Library::default();
    for (id, scan) in scans {
        library.launchers.push(LauncherInfo {
            id,
            installed: scan.installed,
            problems: scan.problems,
        });
        library.games.extend(scan.games);
    }
    let mut seen = HashSet::new();
    library.games.retain(|g| seen.insert(g.id.clone()));
    drop_shared_folders(&mut library.games);
    library
        .games
        .sort_by_cached_key(|g| (g.name.to_lowercase(), g.id.clone()));
    library
}

/// Pasta comparavel: minusculas, `\` e sem barra final.
fn folder_key(path: &Path) -> String {
    let text = win::simplify(path).replace('/', "\\").to_lowercase();
    text.trim_end_matches('\\').to_string()
}

/// Um jogo do Steam ou da Epic que tambem precisa da EA ou da Ubisoft aparece
/// nos dois: fica so o da loja, que e quem o abre. A mesma pasta em quaisquer
/// dois launchers conta uma vez.
fn drop_shared_folders(games: &mut Vec<Game>) {
    // Quem fica: primeiro as lojas, por fim os clientes que vem atras delas.
    fn rank(id: LauncherId) -> u8 {
        match id {
            LauncherId::Steam => 0,
            LauncherId::Epic => 1,
            LauncherId::Xbox => 2,
            LauncherId::Gog => 3,
            LauncherId::BattleNet => 4,
            LauncherId::Riot => 5,
            LauncherId::Ea => 6,
            LauncherId::Ubisoft => 7,
            // Nunca vem da procura.
            LauncherId::Added => 8,
        }
    }
    let within = |a: &str, b: &str| a.strip_prefix(b).is_some_and(|r| r.starts_with('\\'));
    let folders: Vec<(LauncherId, String)> = games
        .iter()
        .map(|g| (g.launcher, folder_key(&g.install_dir)))
        .collect();
    let mut index = 0;
    games.retain(|_| {
        let (launcher, folder) = &folders[index];
        index += 1;
        let add_on = matches!(launcher, LauncherId::Ea | LauncherId::Ubisoft);
        if folder.is_empty() {
            return true;
        }
        // A EA e a Ubisoft registam tambem o que o Steam instalou.
        if add_on && folder.contains("\\steamapps\\common\\") {
            return false;
        }
        !folders.iter().any(|(other, path)| {
            rank(*other) < rank(*launcher)
                && !path.is_empty()
                && (path == folder || add_on && (within(folder, path) || within(path, folder)))
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(id: &str, name: &str) -> Game {
        Game {
            id: id.into(),
            launcher: LauncherId::Steam,
            name: name.into(),
            install_dir: std::path::PathBuf::new(),
            size_bytes: None,
            last_played: None,
            launcher_minutes: None,
            launch: LaunchTarget::Uri(String::new()),
            art: Art::default(),
        }
    }

    fn good() -> Scan {
        Scan {
            installed: true,
            games: vec![game("b", "zelo"), game("a", "Abrigo"), game("b", "zelo")],
            problems: Vec::new(),
        }
    }

    #[test]
    fn the_same_folder_counts_once() {
        let at = |launcher: LauncherId, id: &str, dir: &str| Game {
            launcher,
            install_dir: dir.into(),
            ..game(id, id)
        };
        let mut games = vec![
            at(LauncherId::Ubisoft, "u1", r"d:\jogos\anno\"),
            at(LauncherId::Epic, "e1", "D:/Jogos/Anno"),
            at(LauncherId::Ea, "a1", r"C:\L\Outro\sub"),
            at(LauncherId::Steam, "s1", r"C:\L\Outro"),
            at(LauncherId::Ea, "a2", r"E:\SteamLibrary\steamapps\common\X"),
            at(LauncherId::Ea, "a3", r"C:\L\Outro 2"),
            at(LauncherId::BattleNet, "b1", r"E:\WoW"),
            at(LauncherId::BattleNet, "b2", r"E:\WoW"),
        ];
        drop_shared_folders(&mut games);
        let ids: Vec<&str> = games.iter().map(|g| g.id.as_str()).collect();
        assert_eq!(ids, ["e1", "s1", "a3", "b1", "b2"]);
    }

    #[test]
    fn stored_launcher_values_stay_the_same() {
        let values: Vec<String> = LauncherId::ALL
            .iter()
            .map(|id| serde_json::to_string(id).unwrap())
            .collect();
        assert_eq!(
            values,
            [
                "\"Steam\"",
                "\"Epic\"",
                "\"Xbox\"",
                "\"Gog\"",
                "\"Ea\"",
                "\"Ubisoft\"",
                "\"BattleNet\"",
                "\"Riot\""
            ]
        );
        let keys: Vec<&str> = LauncherId::ALL.iter().map(|id| id.key()).collect();
        assert_eq!(
            keys,
            [
                "steam",
                "epic",
                "xbox",
                "gog",
                "ea",
                "ubisoft",
                "battlenet",
                "riot"
            ]
        );
        // Uma procura guardada por uma versao anterior continua legivel.
        let art: Art = serde_json::from_str(r#"{"wide":null,"hero":null,"icon":null}"#).unwrap();
        assert_eq!(art, Art::default());
    }

    #[test]
    fn one_failure_does_not_hide_the_others() {
        let done = std::sync::atomic::AtomicUsize::new(0);
        let library = scan_from(
            &[
                (LauncherId::Steam, good),
                (LauncherId::Epic, || panic!("falha de teste")),
            ],
            &|_| {
                done.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            },
        );
        assert_eq!(done.into_inner(), 2);
        let names: Vec<&str> = library.games.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["Abrigo", "zelo"]);
        assert_eq!(library.launchers.len(), 2);
        assert!(library.launchers[0].problems.is_empty());
        assert!(!library.launchers[1].problems.is_empty());
    }
}

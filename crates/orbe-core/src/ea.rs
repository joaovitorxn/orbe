//! Jogos da EA App: chaves de instalacao e `__Installer\installerdata.xml`.
//! Os ficheiros protegidos da EA nao sao lidos.
use crate::model::Problem;
use std::collections::HashSet;
use std::path::PathBuf;

use crate::Scan;
use crate::client::{self, Sizer};
use crate::model::{Game, LaunchTarget, LauncherId};
use crate::registry::{Registry, SystemRegistry, protocol_program, uninstall_entries};
use crate::win::{self, Hive};

/// Ramos onde os instaladores da EA guardam `Install Dir`.
const ROOTS: [&str; 4] = [
    r"SOFTWARE\WOW6432Node\EA Games",
    r"SOFTWARE\EA Games",
    r"SOFTWARE\WOW6432Node\Origin Games",
    r"SOFTWARE\WOW6432Node\Respawn",
];

const DESKTOP: [&str; 2] = [
    r"SOFTWARE\WOW6432Node\Electronic Arts\EA Desktop",
    r"SOFTWARE\Electronic Arts\EA Desktop",
];

pub(crate) fn scan() -> Scan {
    // As pastas habituais, em todos os discos.
    let folders: Vec<PathBuf> = win::local_drives()
        .iter()
        .flat_map(|drive| {
            [
                r"Program Files\EA Games",
                r"Program Files (x86)\Origin Games",
                "EA Games",
            ]
            .map(|folder| drive.join(folder))
        })
        .collect();
    scan_with(&SystemRegistry, &folders)
}

fn has_client(registry: &dyn Registry) -> bool {
    let registered = DESKTOP.iter().any(|key| {
        ["DesktopAppPath", "LauncherAppPath", "ClientPath"]
            .iter()
            .filter_map(|name| registry.string(Hive::LocalMachine, key, name))
            .any(|path| client::local_file(&path).is_some())
    });
    registered
        || ["origin2", "link2ea"]
            .iter()
            .filter_map(|scheme| protocol_program(registry, scheme))
            .any(|path| client::local_file(&path).is_some())
}

/// Pastas que podem ter um jogo: registo, desinstalacao e pastas habituais.
fn candidates(registry: &dyn Registry, folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for root in ROOTS {
        for key in registry.subkeys(Hive::LocalMachine, root) {
            let key = format!(r"{root}\{key}");
            found.extend(
                registry
                    .string(Hive::LocalMachine, &key, "Install Dir")
                    .and_then(|p| client::local_dir(&p)),
            );
        }
    }
    let entries = uninstall_entries(registry, |_, publisher| {
        publisher.to_ascii_lowercase().contains("electronic arts")
    });
    found.extend(
        entries
            .iter()
            .filter_map(|e| client::local_dir(&e.location)),
    );
    for folder in folders {
        if let Ok(entries) = std::fs::read_dir(folder) {
            found.extend(entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
        }
    }
    let mut seen = HashSet::new();
    found.retain(|p| seen.insert(crate::folder_key(p)));
    found
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Manifest {
    ids: Vec<String>,
    title: Option<String>,
    /// Executavel, relativo a pasta do jogo.
    exe: Option<String>,
}

fn is_content_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
}

/// Aceita o formato atual (`DiPManifest`) e o antigo (`game`).
fn parse_manifest(xml: &str) -> Option<Manifest> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let elements = || doc.descendants().filter(|n| n.is_element());
    let named = |name: &'static str| elements().filter(move |n| n.tag_name().name() == name);
    let text = |n: roxmltree::Node| n.text().and_then(client::clean_name);

    let mut ids: Vec<String> = Vec::new();
    for id in named("contentID").filter_map(text) {
        if is_content_id(&id) && !ids.contains(&id) && ids.len() < 16 {
            ids.push(id);
        }
    }
    let english = |n: &roxmltree::Node| n.attribute("locale") == Some("en_US");
    let title = named("gameTitle")
        .find(english)
        .or_else(|| named("gameTitle").next())
        .and_then(text)
        .or_else(|| {
            named("localeInfo")
                .find(english)
                .or_else(|| named("localeInfo").next())?
                .children()
                .find(|c| c.tag_name().name() == "title")
                .and_then(text)
        });
    let exe = named("launcher")
        .filter(|l| {
            !l.children()
                .any(|c| c.tag_name().name() == "trial" && matches!(c.text(), Some("1" | "true")))
        })
        .find_map(|l| {
            let path = l.children().find(|c| c.tag_name().name() == "filePath")?;
            // `[HKEY_LOCAL_MACHINE\...\Install Dir]bin\jogo.exe`
            let path = path.text()?.trim();
            Some(path.rsplit(']').next()?.to_string())
        });
    Some(Manifest { ids, title, exe })
}

pub(crate) fn scan_with(registry: &dyn Registry, folders: &[PathBuf]) -> Scan {
    let installed = has_client(registry);
    let sizer = Sizer::new();
    let mut games = Vec::new();
    let mut seen = HashSet::new();
    let mut unreadable = 0usize;
    let mut orphans = 0usize;
    for dir in candidates(registry, folders) {
        let file = dir.join("__Installer").join("installerdata.xml");
        if !file.is_file() {
            continue;
        }
        let Some(manifest) = win::read_text(&file).and_then(|t| parse_manifest(&t)) else {
            unreadable += 1;
            continue;
        };
        if manifest.ids.is_empty() {
            continue;
        }
        if !installed {
            orphans += 1;
            continue;
        }
        if let Some(game) = to_game(manifest, dir, &sizer)
            && seen.insert(game.id.clone())
        {
            games.push(game);
        }
    }
    let mut problems = Vec::new();
    if unreadable > 0 {
        problems.push(Problem::EaData { count: unreadable });
    }
    problems.extend(client::without_client(orphans));
    Scan {
        installed,
        games,
        problems,
    }
}

fn to_game(manifest: Manifest, dir: PathBuf, sizer: &Sizer) -> Option<Game> {
    let first = manifest.ids.first()?;
    let id = format!("ea:{first}");
    let launch = format!("origin2://game/launch?offerIds={}", manifest.ids.join(","));
    let name = manifest.title.or_else(|| client::folder_name(&dir))?;
    let exe = manifest
        .exe
        .and_then(|e| client::exe_inside(&dir, &e))
        .or_else(|| client::guess_exe(&dir));
    Some(client::game(
        LauncherId::Ea,
        id,
        name,
        dir,
        LaunchTarget::Uri(launch),
        exe,
        sizer,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{FakeRegistry, TempDir};

    const NEW: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<DiPManifest version="4.0">
  <contentIDs><contentID>1011172</contentID><contentID>1011173</contentID>
    <contentID>x&amp;autoDownload=1</contentID></contentIDs>
  <gameTitles><gameTitle locale="fr_FR">Jeu</gameTitle>
    <gameTitle locale="en_US">Jogo Ágil</gameTitle></gameTitles>
  <runtime>
    <launcher><trial>1</trial><filePath>[HKEY_LOCAL_MACHINE\SOFTWARE\EA Games\J\Install Dir]demo.exe</filePath></launcher>
    <launcher><filePath>[HKEY_LOCAL_MACHINE\SOFTWARE\EA Games\J\Install Dir]bin\jogo.exe</filePath></launcher>
  </runtime>
</DiPManifest>"#;

    const OLD: &str = r#"<game manifestVersion="2.0"><contentIDs><contentID>71592</contentID></contentIDs>
<metadata><localeInfo locale="en_US"><title>Antigo</title></localeInfo></metadata></game>"#;

    fn client(temp: &TempDir, registry: &mut FakeRegistry) {
        let exe = temp.write("EA/EADesktop.exe", "x");
        registry.set(DESKTOP[0], "DesktopAppPath", &exe.to_string_lossy());
    }

    fn library(temp: &TempDir) -> (FakeRegistry, Vec<PathBuf>) {
        let mut registry = FakeRegistry::default();
        let new = temp.dir("Outra/Jogo Ágil");
        temp.write("Outra/Jogo Ágil/__Installer/installerdata.xml", NEW);
        temp.write("Outra/Jogo Ágil/bin/jogo.exe", "x");
        temp.write("EA Games/Antigo/__Installer/installerdata.xml", OLD);
        temp.write("EA Games/Antigo/a.exe", "x");
        temp.write("EA Games/Estragado/__Installer/installerdata.xml", "<a");
        temp.dir("EA Games/Sem dados");
        registry.set(
            r"SOFTWARE\WOW6432Node\EA Games\J",
            "Install Dir",
            &format!(r"{}\", new.display()),
        );
        registry.set(
            r"SOFTWARE\WOW6432Node\EA Games\Gone",
            "Install Dir",
            &temp.path().join("nada").to_string_lossy(),
        );
        (registry, vec![temp.path().join("EA Games")])
    }

    #[test]
    fn finds_games_by_registry_and_folder() {
        let temp = TempDir::new("ea");
        let (mut registry, folders) = library(&temp);
        client(&temp, &mut registry);
        let scan = scan_with(&registry, &folders);
        assert!(scan.installed);
        assert_eq!(scan.problems, [Problem::EaData { count: 1 }]);
        assert_eq!(scan.games.len(), 2);
        let game = scan.games.iter().find(|g| g.id == "ea:1011172").unwrap();
        assert_eq!(game.name, "Jogo Ágil");
        assert_eq!(
            game.launch,
            LaunchTarget::Uri("origin2://game/launch?offerIds=1011172,1011173".into())
        );
        assert!(game.art.exe.as_ref().unwrap().ends_with(r"bin\jogo.exe"));
        assert!(scan.games.iter().any(|g| g.name == "Antigo"));
    }

    #[test]
    fn games_without_the_client_are_not_listed() {
        let temp = TempDir::new("ea-orphan");
        let (registry, folders) = library(&temp);
        let scan = scan_with(&registry, &folders);
        assert!(!scan.installed && scan.games.is_empty());
        assert!(scan.problems.contains(&Problem::NoClient { count: 2 }));
    }
}

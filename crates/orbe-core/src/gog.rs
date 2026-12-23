//! Jogos da GOG: registo `GOG.com\Games` e `goggame-<id>.info`.
use crate::model::Problem;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::Scan;
use crate::client::{self, Sizer};
use crate::model::{Game, LaunchTarget, LauncherId};
use crate::registry::{Registry, SystemRegistry, protocol_program};
use crate::win::{self, Hive};

const GAMES: &str = r"SOFTWARE\WOW6432Node\GOG.com\Games";
const GALAXY_PATHS: &str = r"SOFTWARE\WOW6432Node\GOG.com\GalaxyClient\paths";

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Info {
    name: String,
    root_game_id: String,
    play_tasks: Vec<Task>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Task {
    is_primary: bool,
    #[serde(rename = "type")]
    kind: String,
    path: String,
    arguments: String,
    working_dir: String,
}

pub(crate) fn scan() -> Scan {
    scan_with(&SystemRegistry)
}

fn galaxy(registry: &dyn Registry) -> Option<PathBuf> {
    registry
        .string(Hive::LocalMachine, GALAXY_PATHS, "client")
        .and_then(|dir| client::local_dir(&dir))
        .map(|dir| dir.join("GalaxyClient.exe"))
        .filter(|p| p.is_file())
        .or_else(|| {
            client::local_file(&protocol_program(registry, "goggalaxy")?).filter(|p| {
                p.file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case("GalaxyClient.exe"))
            })
        })
}

pub(crate) fn scan_with(registry: &dyn Registry) -> Scan {
    let galaxy = galaxy(registry);
    let sizer = Sizer::new();
    let mut games = Vec::new();
    let mut seen = HashSet::new();
    let mut unreadable = 0usize;
    for id in registry.subkeys(Hive::LocalMachine, GAMES) {
        if id.is_empty() || id.len() > 20 || !id.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let key = format!(r"{GAMES}\{id}");
        let value = |name: &str| registry.string(Hive::LocalMachine, &key, name);
        // DLC: depende de outro produto.
        if value("dependsOn").is_some_and(|d| !d.trim().is_empty()) {
            continue;
        }
        let Some(dir) = value("path").and_then(|p| client::local_dir(&p)) else {
            continue;
        };
        let file = dir.join(format!("goggame-{id}.info"));
        let info = if file.exists() {
            let info = win::read_text(&file).and_then(|t| serde_json::from_str::<Info>(&t).ok());
            unreadable += usize::from(info.is_none());
            info
        } else {
            None
        };
        if info
            .as_ref()
            .is_some_and(|i| !i.root_game_id.is_empty() && i.root_game_id != id)
        {
            continue;
        }
        let registry_exe = value("exe").and_then(|e| client::local_file(&e));
        let entry = Entry {
            id: &id,
            dir,
            info,
            registry_name: value("gameName"),
            registry_exe: registry_exe.filter(|p| client::is_exe(p)),
        };
        if let Some(game) = to_game(entry, galaxy.as_deref(), &sizer)
            && seen.insert(game.id.clone())
        {
            games.push(game);
        }
    }
    let problems = (unreadable > 0)
        .then_some(Problem::GogFiles { count: unreadable })
        .into_iter()
        .collect();
    Scan {
        installed: galaxy.is_some(),
        games,
        problems,
    }
}

struct Entry<'a> {
    id: &'a str,
    dir: PathBuf,
    info: Option<Info>,
    registry_name: Option<String>,
    registry_exe: Option<PathBuf>,
}

/// O programa principal segundo o `.info`, com argumentos e pasta de trabalho.
fn primary(dir: &Path, info: &Info) -> Option<(PathBuf, Vec<String>, PathBuf)> {
    let task = info
        .play_tasks
        .iter()
        .find(|t| t.is_primary && (t.kind.is_empty() || t.kind.eq_ignore_ascii_case("FileTask")))?;
    let exe = client::exe_inside(dir, &task.path)?;
    let working = client::inside(dir, &task.working_dir)
        .filter(|p| !task.working_dir.is_empty() && p.is_dir())
        .or_else(|| exe.parent().map(Path::to_path_buf))?;
    Some((exe, win::split_arguments(&task.arguments), working))
}

fn to_game(entry: Entry, galaxy: Option<&Path>, sizer: &Sizer) -> Option<Game> {
    let task = entry.info.as_ref().and_then(|i| primary(&entry.dir, i));
    // Um `.info` sem tarefas e conteudo extra, nao um jogo.
    if entry.info.as_ref().is_some_and(|i| i.play_tasks.is_empty()) {
        return None;
    }
    let exe = task
        .as_ref()
        .map(|t| t.0.clone())
        .or_else(|| entry.registry_exe.clone());
    let launch = match galaxy {
        Some(galaxy) => LaunchTarget::Exe {
            exe: galaxy.to_path_buf(),
            args: vec![
                "/launchViaAutostart".into(),
                "/command=runGame".into(),
                format!("/gameId={}", entry.id),
                format!("/path={}", entry.dir.display()),
            ],
            dir: galaxy.parent()?.to_path_buf(),
        },
        None => {
            let (exe, args, dir) = match task {
                Some(task) => task,
                None => {
                    let exe = entry.registry_exe.clone()?;
                    let dir = exe.parent()?.to_path_buf();
                    (exe, Vec::new(), dir)
                }
            };
            LaunchTarget::Exe { exe, args, dir }
        }
    };
    let name = entry
        .info
        .as_ref()
        .and_then(|i| client::clean_name(&i.name))
        .or_else(|| client::clean_name(entry.registry_name.as_deref()?))
        .or_else(|| client::folder_name(&entry.dir))?;
    let icon = Some(entry.dir.join(format!("goggame-{}.ico", entry.id))).filter(|p| p.is_file());
    let mut game = client::game(
        LauncherId::Gog,
        format!("gog:{}", entry.id),
        name,
        entry.dir,
        launch,
        exe,
        sizer,
    );
    game.art.icon = icon;
    Some(game)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{FakeRegistry, TempDir};

    fn register(registry: &mut FakeRegistry, id: &str, dir: &Path, extra: &[(&str, &str)]) {
        let key = format!(r"{GAMES}\{id}");
        registry.set(&key, "path", &dir.to_string_lossy());
        registry.set(&key, "gameName", &format!("Registo {id}"));
        for (name, value) in extra {
            registry.set(&key, name, value);
        }
    }

    fn info(id: &str, root: &str, name: &str) -> String {
        format!(
            r#"{{"gameId":"{id}","rootGameId":"{root}","name":"{name}","playTasks":[
            {{"type":"URLTask","isPrimary":false,"link":"x"}},
            {{"type":"FileTask","isPrimary":true,"path":"bin\\jogo.exe","arguments":"-a \"b c\""}}]}}"#
        )
    }

    fn library(temp: &TempDir) -> FakeRegistry {
        let mut registry = FakeRegistry::default();
        let dir = temp.dir("Jogos/Ação Ímpar");
        temp.write("Jogos/Ação Ímpar/bin/jogo.exe", "abcd");
        temp.write("Jogos/Ação Ímpar/goggame-1.ico", "x");
        temp.write(
            "Jogos/Ação Ímpar/goggame-1.info",
            &info("1", "1", "Ação Ímpar"),
        );
        temp.write(
            "Jogos/Ação Ímpar/goggame-2.info",
            &info("2", "1", "Expansão"),
        );
        register(&mut registry, "1", &dir, &[]);
        // DLC pelo registo e pelo `.info`.
        register(&mut registry, "2", &dir, &[]);
        register(&mut registry, "3", &dir, &[("dependsOn", "1")]);
        register(&mut registry, "4", &temp.path().join("sumiu"), &[]);
        let broken = temp.dir("Jogos/Partido");
        let exe = temp.write("Jogos/Partido/p.exe", "x");
        temp.write("Jogos/Partido/goggame-5.info", "{nao e json");
        register(
            &mut registry,
            "5",
            &broken,
            &[("exe", &exe.to_string_lossy())],
        );
        register(&mut registry, "nao-numero", &dir, &[]);
        registry
    }

    #[test]
    fn without_galaxy_games_start_from_their_own_exe() {
        let temp = TempDir::new("gog");
        let scan = scan_with(&library(&temp));
        assert!(!scan.installed);
        assert_eq!(scan.problems, [Problem::GogFiles { count: 1 }]);
        let mut ids: Vec<&str> = scan.games.iter().map(|g| g.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["gog:1", "gog:5"]);
        let game = scan.games.iter().find(|g| g.id == "gog:1").unwrap();
        assert_eq!(game.name, "Ação Ímpar");
        assert!(game.art.icon.is_some());
        assert!(game.size_bytes.unwrap() > 4);
        let dir = temp.path().join("Jogos").join("Ação Ímpar").join("bin");
        assert_eq!(game.art.exe, Some(dir.join("jogo.exe")));
        assert_eq!(
            game.launch,
            LaunchTarget::Exe {
                exe: dir.join("jogo.exe"),
                args: vec!["-a".into(), "b c".into()],
                dir,
            }
        );
        let broken = scan.games.iter().find(|g| g.id == "gog:5").unwrap();
        assert_eq!(broken.name, "Registo 5");
    }

    #[test]
    fn galaxy_starts_the_game_when_present() {
        let temp = TempDir::new("gog-galaxy");
        let mut registry = library(&temp);
        let galaxy = temp.write("Galaxy Ó/GalaxyClient.exe", "x");
        registry.set(
            GALAXY_PATHS,
            "client",
            &galaxy.parent().unwrap().to_string_lossy(),
        );
        let scan = scan_with(&registry);
        assert!(scan.installed);
        let game = scan.games.iter().find(|g| g.id == "gog:1").unwrap();
        let LaunchTarget::Exe { exe, args, .. } = &game.launch else {
            panic!("esperava um programa");
        };
        assert_eq!(exe, &galaxy);
        assert_eq!(args[1..3], ["/command=runGame", "/gameId=1"]);
        assert_eq!(args[3], format!("/path={}", game.install_dir.display()));
    }
}

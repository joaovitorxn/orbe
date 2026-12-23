//! Jogos da Ubisoft Connect: `Ubisoft\Launcher\Installs` e as entradas de
//! desinstalacao `Uplay Install <id>`.
use std::path::PathBuf;

use crate::Scan;
use crate::client::{self, Sizer};
use crate::model::{LaunchTarget, LauncherId};
use crate::registry::{Registry, SystemRegistry, protocol_program, uninstall_entries};
use crate::win::Hive;

const LAUNCHER: &str = r"SOFTWARE\WOW6432Node\Ubisoft\Launcher";
const INSTALLS: &str = r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs";
const UNINSTALL_PREFIX: &str = "Uplay Install ";

pub(crate) fn scan() -> Scan {
    scan_with(&SystemRegistry)
}

fn has_client(registry: &dyn Registry) -> bool {
    let folder = registry
        .string(Hive::LocalMachine, LAUNCHER, "InstallDir")
        .and_then(|p| client::local_dir(&p));
    folder.is_some_and(|dir| {
        ["UbisoftConnect.exe", "upc.exe", "Uplay.exe"]
            .iter()
            .any(|exe| dir.join(exe).is_file())
    }) || protocol_program(registry, "uplay").is_some_and(|p| client::local_file(&p).is_some())
}

pub(crate) fn scan_with(registry: &dyn Registry) -> Scan {
    let installed = has_client(registry);
    let entries = uninstall_entries(registry, |key, _| key.starts_with(UNINSTALL_PREFIX));
    let sizer = Sizer::new();
    let mut games = Vec::new();
    let mut orphans = 0usize;
    for id in registry.subkeys(Hive::LocalMachine, INSTALLS) {
        if id.is_empty() || id.len() > 10 || !id.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let entry = entries
            .iter()
            .find(|e| e.key.strip_prefix(UNINSTALL_PREFIX) == Some(id.as_str()));
        let key = format!(r"{INSTALLS}\{id}");
        let Some(dir) = registry
            .string(Hive::LocalMachine, &key, "InstallDir")
            .and_then(|p| client::local_dir(&p))
        else {
            continue;
        };
        if !installed {
            orphans += 1;
            continue;
        }
        let Some(name) = entry
            .and_then(|e| client::clean_name(&e.name))
            .or_else(|| client::folder_name(&dir))
        else {
            continue;
        };
        let icon: Option<PathBuf> = entry.and_then(|e| client::icon_file(&e.icon));
        let exe = client::guess_exe(&dir);
        let mut game = client::game(
            LauncherId::Ubisoft,
            format!("ubisoft:{id}"),
            name,
            dir,
            LaunchTarget::Uri(format!("uplay://launch/{id}/0")),
            exe,
            &sizer,
        );
        game.art.icon = icon;
        games.push(game);
    }
    Scan {
        installed,
        games,
        problems: client::without_client(orphans).into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::{FakeRegistry, TempDir};

    fn library(temp: &TempDir) -> FakeRegistry {
        let mut registry = FakeRegistry::default();
        let first = temp.dir("Jogos/Coração");
        temp.write("Jogos/Coração/bin/jogo.exe", "maior que o outro");
        temp.write(
            "Jogos/Coração/UnityCrashHandler64.exe",
            "enorme enorme enorme enorme",
        );
        let second = temp.dir("Jogos/Só Pasta");
        let icon = temp.write("icones/1.ico", "x");
        let forward = |p: &std::path::Path| format!("{}/", p.to_string_lossy().replace('\\', "/"));
        for (id, dir) in [("1", &first), ("2", &second), ("abc", &first)] {
            registry.set(&format!(r"{INSTALLS}\{id}"), "InstallDir", &forward(dir));
        }
        registry.set(
            &format!(r"{INSTALLS}\3"),
            "InstallDir",
            &forward(&temp.path().join("nada")),
        );
        registry.set(&format!(r"{INSTALLS}\4"), "Language", "en-US");
        let uninstall =
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Uplay Install 1";
        registry.set(uninstall, "DisplayName", "Coração de Ferro");
        registry.set(uninstall, "DisplayIcon", &icon.to_string_lossy());
        registry
    }

    #[test]
    fn names_from_uninstall_or_folder() {
        let temp = TempDir::new("ubisoft");
        let mut registry = library(&temp);
        temp.write("Launcher/UbisoftConnect.exe", "x");
        registry.set(
            LAUNCHER,
            "InstallDir",
            &temp.path().join("Launcher").to_string_lossy(),
        );
        let scan = scan_with(&registry);
        assert!(scan.installed && scan.problems.is_empty());
        assert_eq!(scan.games.len(), 2);
        let game = scan.games.iter().find(|g| g.id == "ubisoft:1").unwrap();
        assert_eq!(game.name, "Coração de Ferro");
        assert_eq!(game.launch, LaunchTarget::Uri("uplay://launch/1/0".into()));
        assert!(game.art.icon.is_some());
        assert!(game.art.exe.as_ref().unwrap().ends_with(r"bin\jogo.exe"));
        assert!(scan.games.iter().any(|g| g.name == "Só Pasta"));
    }

    #[test]
    fn without_the_client() {
        let temp = TempDir::new("ubisoft-orphan");
        let scan = scan_with(&library(&temp));
        assert!(!scan.installed && scan.games.is_empty());
        assert!(!scan.problems.is_empty());
    }
}

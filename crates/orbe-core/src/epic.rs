//! Jogos da Epic Games, lidos dos manifestos `*.item` do launcher.
use crate::model::Problem;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::model::{Art, Game, LaunchTarget, LauncherId};
use crate::{Scan, win};

#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Item {
    display_name: String,
    install_location: String,
    app_name: String,
    main_game_app_name: String,
    catalog_namespace: String,
    catalog_item_id: String,
    install_size: Option<u64>,
    #[serde(rename = "bIsIncompleteInstall")]
    incomplete: bool,
    #[serde(rename = "bIsApplication")]
    application: Option<bool>,
    app_categories: Vec<String>,
}

pub(crate) fn scan() -> Scan {
    let Some(data) = std::env::var_os("ProgramData") else {
        return Scan::default();
    };
    scan_manifests(&PathBuf::from(data).join(r"Epic\EpicGamesLauncher\Data\Manifests"))
}

pub(crate) fn scan_manifests(dir: &Path) -> Scan {
    if !dir.is_dir() {
        return Scan::default();
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            return Scan {
                installed: true,
                games: Vec::new(),
                problems: vec![Problem::EpicRead {
                    error: error.to_string(),
                }],
            };
        }
    };
    let mut games = Vec::new();
    let mut seen = HashSet::new();
    let mut unreadable = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("item"))
        {
            continue;
        }
        let item = win::read_text(&path).and_then(|t| serde_json::from_str::<Item>(&t).ok());
        let Some(item) = item else {
            unreadable += 1;
            continue;
        };
        if let Some(game) = to_game(item)
            && seen.insert(game.id.clone())
        {
            games.push(game);
        }
    }
    Scan {
        installed: true,
        games,
        problems: (unreadable > 0)
            .then_some(Problem::EpicManifests { count: unreadable })
            .into_iter()
            .collect(),
    }
}

fn to_game(item: Item) -> Option<Game> {
    let has = |wanted: &str| {
        item.app_categories
            .iter()
            .any(|c| c.eq_ignore_ascii_case(wanted))
    };
    let is_dlc = !item.main_game_app_name.is_empty() && item.main_game_app_name != item.app_name;
    let not_a_game = item.application == Some(false)
        || (!item.app_categories.is_empty() && !has("games"))
        || has("engines")
        || has("plugins")
        || item.app_name.starts_with("UE_");
    if item.incomplete || is_dlc || not_a_game || item.display_name.is_empty() {
        return None;
    }
    let install_dir = PathBuf::from(item.install_location.replace('/', "\\"));
    if !install_dir.is_absolute() || !install_dir.is_dir() {
        return None;
    }
    let launch = launch_uri(
        &item.catalog_namespace,
        &item.catalog_item_id,
        &item.app_name,
    )?;
    Some(Game {
        id: format!("epic:{}", item.app_name),
        launcher: LauncherId::Epic,
        name: item.display_name,
        install_dir,
        size_bytes: item.install_size.filter(|&s| s > 0),
        last_played: None,
        launcher_minutes: None,
        launch: LaunchTarget::Uri(launch),
        art: Art::default(),
    })
}

/// Caracteres aceites nos identificadores que entram no endereco.
pub(crate) fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn launch_uri(namespace: &str, item: &str, app: &str) -> Option<String> {
    (is_safe_id(namespace) && is_safe_id(item) && is_safe_id(app)).then(|| {
        format!(
            "com.epicgames.launcher://apps/{namespace}%3A{item}%3A{app}?action=launch&silent=true"
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn item(temp: &TempDir, file: &str, app: &str, extra: &str) {
        let install = temp.dir(&format!("games/{file}"));
        let install = install.to_string_lossy().replace('\\', "\\\\");
        temp.write(
            &format!("Manifests/{file}.item"),
            &format!(
                r#"{{"FormatVersion":0,"DisplayName":"Jogo {file}","InstallLocation":"{install}",
                "AppName":"{app}","CatalogNamespace":"ns1","CatalogItemId":"item1",
                "InstallSize":99{extra}}}"#
            ),
        );
    }

    #[test]
    fn keeps_games_and_skips_the_rest() {
        let temp = TempDir::new("epic");
        let game = r#","bIsApplication":true,"AppCategories":["public","games","applications"]"#;
        item(&temp, "a", "AppA", game);
        item(
            &temp,
            "dlc",
            "Dlc",
            &format!(r#"{game},"MainGameAppName":"AppA""#),
        );
        item(
            &temp,
            "half",
            "Half",
            &format!(r#"{game},"bIsIncompleteInstall":true"#),
        );
        item(&temp, "engine", "UE_5.4", r#","AppCategories":["engines"]"#);
        item(
            &temp,
            "plugin",
            "P",
            r#","AppCategories":["plugins","plugins/engine"]"#,
        );
        item(&temp, "bad", "x&calc", game);
        temp.write("Manifests/broken.item", "{nao e json");
        temp.write("Manifests/outro.txt", "ignorado");

        let scan = scan_manifests(&temp.path().join("Manifests"));
        assert!(scan.installed);
        assert_eq!(scan.problems, [Problem::EpicManifests { count: 1 }]);
        assert_eq!(scan.games.len(), 1);
        let found = &scan.games[0];
        assert_eq!(found.id, "epic:AppA");
        assert_eq!(found.size_bytes, Some(99));
        assert_eq!(
            found.launch,
            LaunchTarget::Uri(
                "com.epicgames.launcher://apps/ns1%3Aitem1%3AAppA?action=launch&silent=true".into()
            )
        );
    }

    #[test]
    fn missing_folder_means_not_installed() {
        let temp = TempDir::new("epic-none");
        let scan = scan_manifests(&temp.path().join("nada"));
        assert!(!scan.installed && scan.games.is_empty() && scan.problems.is_empty());
    }
}

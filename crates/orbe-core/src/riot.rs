//! Jogos da Riot: `ProgramData\Riot Games`, com o cliente em
//! `RiotClientInstalls.json` e um `*.product_settings.yaml` por jogo.
use crate::model::Problem;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::client::{self, Sizer};
use crate::model::{LaunchTarget, LauncherId};
use crate::{Scan, epic, win};

/// Produto, nome, executavel (relativo a pasta do jogo).
const PRODUCTS: &[(&str, &str, &str)] = &[
    ("valorant", "VALORANT", "VALORANT.exe"),
    ("league_of_legends", "League of Legends", "LeagueClient.exe"),
    ("bacon", "Legends of Runeterra", "LoR.exe"),
    ("lion", "2XKO", ""),
];

pub(crate) fn scan() -> Scan {
    let Some(data) = std::env::var_os("ProgramData") else {
        return Scan::default();
    };
    scan_data(&PathBuf::from(data).join("Riot Games"))
}

/// `RiotClientServices.exe`, segundo o ficheiro de instalacoes.
fn client_exe(data: &Path) -> Option<PathBuf> {
    let text = win::read_text(&data.join("RiotClientInstalls.json"))?;
    let installs: Value = serde_json::from_str(&text).ok()?;
    let associated = installs
        .get("associated_client")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|clients| clients.values());
    ["rc_default", "rc_live"]
        .iter()
        .filter_map(|key| installs.get(key))
        .chain(associated)
        .filter_map(Value::as_str)
        .filter_map(client::local_file)
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("RiotClientServices.exe"))
        })
}

/// Um valor de topo de um YAML simples, com ou sem aspas.
fn yaml_value(text: &str, key: &str) -> Option<String> {
    let value = text.lines().find_map(|line| {
        line.trim_start_matches('\u{feff}')
            .strip_prefix(key)?
            .strip_prefix(':')
    })?;
    let value = value.trim();
    if let Some(quoted) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        return Some(quoted.replace("''", "'"));
    }
    match value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        Some(quoted) => Some(unescape(quoted)),
        None => Some(value.to_string()),
    }
    .filter(|v| !v.is_empty() && v != "null")
}

/// Os escapes que um YAML entre aspas usa em caminhos.
fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(next) = chars.next() else { break };
        let digits = match next {
            'x' => 2,
            'u' => 4,
            'U' => 8,
            other => {
                out.push(other);
                continue;
            }
        };
        let hex: String = chars.by_ref().take(digits).collect();
        out.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
    }
    out
}

/// O cliente, o Vanguard e afins nao sao jogos.
fn is_client(product: &str) -> bool {
    ["riot_client", "riot-client", "vanguard", "vgc"]
        .iter()
        .any(|p| product.starts_with(p))
}

pub(crate) fn scan_data(data: &Path) -> Scan {
    let client = client_exe(data);
    let sizer = Sizer::new();
    let mut games = Vec::new();
    let mut orphans = 0usize;
    let mut unreadable = 0usize;
    let folders = std::fs::read_dir(data.join("Metadata"))
        .into_iter()
        .flatten()
        .flatten();
    for folder in folders {
        // `<produto>.<linha>`, como `valorant.live`.
        let key = folder.file_name().to_string_lossy().into_owned();
        let Some((product, patchline)) = key.rsplit_once('.') else {
            continue;
        };
        if !epic::is_safe_id(product) || !epic::is_safe_id(patchline) || is_client(product) {
            continue;
        }
        let file = folder.path().join(format!("{key}.product_settings.yaml"));
        if !file.is_file() {
            continue;
        }
        let Some(text) = win::read_text(&file) else {
            unreadable += 1;
            continue;
        };
        // Sem caminho: nao esta instalado.
        let Some(path) = yaml_value(&text, "product_install_full_path") else {
            continue;
        };
        let Some(dir) = client::local_dir(&path) else {
            continue;
        };
        let Some(client) = client.as_deref() else {
            orphans += 1;
            continue;
        };
        let known = PRODUCTS.iter().find(|p| p.0 == product);
        let Some(mut name) = known
            .map(|p| p.1.to_string())
            .or_else(|| {
                let shortcut = yaml_value(&text, "shortcut_name")?;
                client::clean_name(shortcut.strip_suffix(".lnk").unwrap_or(&shortcut))
            })
            .or_else(|| client::clean_name(&product.replace('_', " ")))
        else {
            continue;
        };
        if patchline != "live" && known.is_some() {
            name = format!("{name} ({})", patchline.to_uppercase());
        }
        let exe = known
            .filter(|p| !p.2.is_empty())
            .and_then(|p| client::exe_inside(&dir, p.2))
            .or_else(|| client::guess_exe(&dir));
        let launch = LaunchTarget::Exe {
            exe: client.to_path_buf(),
            args: vec![
                format!("--launch-product={product}"),
                format!("--launch-patchline={patchline}"),
            ],
            dir: client.parent().unwrap_or(&dir).to_path_buf(),
        };
        let icon = Some(folder.path().join(format!("{key}.ico"))).filter(|p| p.is_file());
        let mut game = client::game(
            LauncherId::Riot,
            format!("riot:{key}"),
            name,
            dir,
            launch,
            exe,
            &sizer,
        );
        game.art.icon = icon;
        games.push(game);
    }
    let mut problems = Vec::new();
    if unreadable > 0 {
        problems.push(Problem::RiotData { count: unreadable });
    }
    problems.extend(client::without_client(orphans));
    Scan {
        installed: client.is_some(),
        games,
        problems,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn settings(temp: &TempDir, key: &str, path: &str) {
        temp.write(
            &format!("Data/Metadata/{key}/{key}.product_settings.yaml"),
            &format!(
                "auto_patching_enabled_by_player: false\nproduct_install_full_path: \"{path}\"\nshortcut_name: \"Atalho.lnk\"\n"
            ),
        );
    }

    fn library(temp: &TempDir) {
        let forward = |p: PathBuf| p.to_string_lossy().replace('\\', "/");
        let valorant = temp.dir("Jogos Ó/VALORANT/live");
        temp.write("Jogos Ó/VALORANT/live/VALORANT.exe", "x");
        settings(temp, "valorant.live", &forward(valorant.clone()));
        settings(temp, "league_of_legends.pbe", &forward(valorant.clone()));
        settings(temp, "riot_client.ux", &forward(valorant.clone()));
        settings(temp, "bacon.live", &forward(temp.path().join("nada")));
        settings(temp, "a&b.live", &forward(valorant));
        temp.write(
            "Data/Metadata/lion.live/lion.live.product_settings.yaml",
            "x: [",
        );
    }

    #[test]
    fn scans_metadata_and_builds_the_client_call() {
        let temp = TempDir::new("riot");
        library(&temp);
        let client = temp.write("Cliente/RiotClientServices.exe", "x");
        temp.write(
            "Data/RiotClientInstalls.json",
            &format!(
                r#"{{"rc_default":"{}"}}"#,
                client.to_string_lossy().replace('\\', "/")
            ),
        );
        let scan = scan_data(&temp.path().join("Data"));
        assert!(scan.installed && scan.problems.is_empty());
        let mut ids: Vec<&str> = scan.games.iter().map(|g| g.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["riot:league_of_legends.pbe", "riot:valorant.live"]);
        let game = scan.games.iter().find(|g| g.name == "VALORANT").unwrap();
        assert!(game.art.exe.as_ref().unwrap().ends_with("VALORANT.exe"));
        assert_eq!(
            game.launch,
            LaunchTarget::Exe {
                exe: client.clone(),
                args: vec![
                    "--launch-product=valorant".into(),
                    "--launch-patchline=live".into()
                ],
                dir: client.parent().unwrap().to_path_buf(),
            }
        );
        assert!(
            scan.games
                .iter()
                .any(|g| g.name == "League of Legends (PBE)")
        );
    }

    #[test]
    fn missing_or_corrupt_client_file() {
        let temp = TempDir::new("riot-none");
        let scan = scan_data(&temp.path().join("Data"));
        assert!(!scan.installed && scan.games.is_empty() && scan.problems.is_empty());
        library(&temp);
        temp.write("Data/RiotClientInstalls.json", "{");
        let scan = scan_data(&temp.path().join("Data"));
        assert!(!scan.installed && scan.games.is_empty());
        assert!(!scan.problems.is_empty());
    }

    #[test]
    fn yaml_values() {
        let text = "a: 'C:/d''e'\nb: \"C:\\\\x\\xE9\"\nc: C:/plain\n  d: nested\ne: null\n";
        assert_eq!(yaml_value(text, "a").unwrap(), "C:/d'e");
        assert_eq!(yaml_value(text, "b").unwrap(), r"C:\xé");
        assert_eq!(yaml_value(text, "c").unwrap(), "C:/plain");
        assert_eq!(yaml_value(text, "d"), None);
        assert_eq!(yaml_value(text, "e"), None);
    }
}

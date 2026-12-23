//! Jogos do Steam, lidos apenas dos ficheiros locais.
use crate::model::Problem;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::model::{Art, Game, LaunchTarget, LauncherId};
use crate::win::{self, Hive};
use crate::{Scan, vdf};

const STATE_FULLY_INSTALLED: u32 = 4;

pub(crate) fn scan() -> Scan {
    let Some(root) = find_root() else {
        return Scan::default();
    };
    let active = win::registry_u32(
        Hive::CurrentUser,
        r"Software\Valve\Steam\ActiveProcess",
        "ActiveUser",
    )
    .filter(|&user| user != 0);
    scan_root(&root, active)
}

fn find_root() -> Option<PathBuf> {
    let user = win::registry_string(Hive::CurrentUser, r"Software\Valve\Steam", "SteamPath");
    let machine = win::registry_string(
        Hive::LocalMachine,
        r"SOFTWARE\WOW6432Node\Valve\Steam",
        "InstallPath",
    );
    [user, machine]
        .into_iter()
        .flatten()
        .map(|p| PathBuf::from(p.replace('/', "\\")))
        .find(|p| p.join("steamapps").is_dir())
}

pub(crate) fn scan_root(root: &Path, active_user: Option<u32>) -> Scan {
    let mut problems = Vec::new();
    let playtimes = playtimes(root, active_user);
    let cache = root.join("appcache").join("librarycache");
    let mut games: Vec<Game> = Vec::new();
    let mut seen = HashSet::new();
    let mut unreadable = 0usize;

    for library in library_dirs(root, &mut problems) {
        let steamapps = library.join("steamapps");
        let Ok(entries) = std::fs::read_dir(&steamapps) else {
            problems.push(Problem::SteamLibrary {
                path: library.display().to_string(),
            });
            continue;
        };
        for entry in entries.flatten() {
            let file = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if !(file.starts_with("appmanifest_") && file.ends_with(".acf")) {
                continue;
            }
            let Some(manifest) = win::read_text(&entry.path()).and_then(|t| parse_manifest(&t))
            else {
                unreadable += 1;
                continue;
            };
            if manifest.state & STATE_FULLY_INSTALLED == 0
                || is_tool(manifest.appid, &manifest.name)
            {
                continue;
            }
            let install_dir = steamapps.join("common").join(&manifest.install_dir);
            if !install_dir.is_dir() || !seen.insert(manifest.appid) {
                continue;
            }
            let played = playtimes.get(&manifest.appid);
            games.push(Game {
                id: format!("steam:{}", manifest.appid),
                launcher: LauncherId::Steam,
                name: manifest.name,
                size_bytes: real_size(manifest.size, &install_dir),
                install_dir,
                last_played: manifest
                    .last_played
                    .or_else(|| played.and_then(|p| p.last_played)),
                launcher_minutes: played.and_then(|p| p.minutes),
                launch: LaunchTarget::Uri(format!("steam://rungameid/{}", manifest.appid)),
                art: find_art(&cache, manifest.appid),
            });
        }
    }
    if unreadable > 0 {
        problems.push(Problem::SteamManifests { count: unreadable });
    }
    Scan {
        installed: true,
        games,
        problems,
    }
}

/// Bibliotecas declaradas em `libraryfolders.vdf`, mais a propria instalacao.
fn library_dirs(root: &Path, problems: &mut Vec<Problem>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let file = root.join("steamapps").join("libraryfolders.vdf");
    if file.exists() {
        match win::read_text(&file).map(|t| vdf::parse(&t)) {
            Some(Ok(doc)) => {
                let folders = doc.obj("libraryfolders").unwrap_or(&doc);
                for (key, value) in &folders.0 {
                    if key.parse::<u32>().is_err() {
                        continue;
                    }
                    // Formato atual: objeto com "path". Antigo: o caminho direto.
                    let path = match value {
                        vdf::Value::Str(s) => Some(s.as_str()),
                        vdf::Value::Obj(o) => o.str("path"),
                    };
                    if let Some(path) = path.filter(|p| Path::new(p).is_absolute()) {
                        dirs.push(PathBuf::from(path.replace('/', "\\")));
                    }
                }
            }
            _ => problems.push(Problem::SteamLibraryList),
        }
    }
    dirs.push(root.to_path_buf());
    let mut seen = HashSet::new();
    dirs.retain(|d| seen.insert(d.to_string_lossy().trim_end_matches('\\').to_lowercase()));
    dirs
}

#[derive(Debug, PartialEq, Eq)]
struct Manifest {
    appid: u32,
    name: String,
    install_dir: String,
    state: u32,
    size: Option<u64>,
    last_played: Option<i64>,
}

fn parse_manifest(text: &str) -> Option<Manifest> {
    let doc = vdf::parse(text).ok()?;
    let app = doc.obj("AppState")?;
    let install_dir = app.str("installdir")?;
    // Um unico nome de pasta: nada que saia de `steamapps\common`.
    if install_dir.is_empty()
        || install_dir == "."
        || install_dir == ".."
        || install_dir.contains(['\\', '/', ':'])
    {
        return None;
    }
    Some(Manifest {
        appid: app.str("appid")?.parse().ok()?,
        name: app.str("name").filter(|n| !n.is_empty())?.to_string(),
        install_dir: install_dir.to_string(),
        state: app.str("StateFlags")?.parse().ok()?,
        size: app.str("SizeOnDisk").and_then(|s| s.parse().ok()),
        last_played: app
            .str("LastPlayed")
            .and_then(|s| s.parse().ok())
            .filter(|&t| t > 0),
    })
}

/// Ferramentas, redistribuiveis e runtimes que o Steam instala como "apps".
fn is_tool(appid: u32, name: &str) -> bool {
    const IDS: &[u32] = &[
        228980,  // Steamworks Common Redistributables
        250820,  // SteamVR
        858280,  // Proton 3.7
        930400,  // Proton 3.16
        961940,  // Proton 3.16 Beta
        1054830, // Proton 4.2
        1070560, // Steam Linux Runtime 1.0
        1113280, // Proton 4.11
        1161040, // Proton BattlEye Runtime
        1245040, // Proton 5.0
        1391110, // Steam Linux Runtime 2.0
        1420170, // Proton 5.13
        1493710, // Proton Experimental
        1580130, // Proton 6.3
        1628350, // Steam Linux Runtime 3.0
        1826330, // Proton EasyAntiCheat Runtime
        1887720, // Proton 7.0
        2180100, // Proton Hotfix
        2348590, // Proton 8.0
        2805730, // Proton 9.0
    ];
    if IDS.contains(&appid) {
        return true;
    }
    let name = name.to_ascii_lowercase();
    let proton_version = name
        .strip_prefix("proton ")
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
    proton_version
        || [
            "proton experimental",
            "proton hotfix",
            "proton battleye",
            "proton easyanticheat",
            "steam linux runtime",
            "steamworks common",
            "steamworks sdk",
            "steamvr",
        ]
        .iter()
        .any(|prefix| name.starts_with(prefix))
        || name.ends_with("dedicated server")
}

#[derive(Debug, Default, Clone, Copy)]
struct Playtime {
    minutes: Option<u32>,
    last_played: Option<i64>,
}

/// Conta usada por ultimo: a ativa no registo ou a do `localconfig.vdf` mais
/// recente. Nao se le `loginusers.vdf`, que tem nomes de conta.
fn local_config(root: &Path, active_user: Option<u32>) -> Option<PathBuf> {
    let userdata = root.join("userdata");
    let config_of = |dir: PathBuf| dir.join("config").join("localconfig.vdf");
    if let Some(user) = active_user {
        let file = config_of(userdata.join(user.to_string()));
        if file.is_file() {
            return Some(file);
        }
    }
    std::fs::read_dir(&userdata)
        .ok()?
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_str()
                .and_then(|n| n.parse::<u64>().ok())
                .is_some_and(|n| n != 0)
        })
        .filter_map(|e| {
            let file = config_of(e.path());
            let modified = std::fs::metadata(&file).ok()?.modified().ok()?;
            Some((modified, file))
        })
        .max()
        .map(|(_, file)| file)
}

/// So extrai `Playtime` e `LastPlayed` de cada app; o resto do ficheiro
/// (que inclui credenciais) nunca e copiado.
fn parse_playtimes(text: &str) -> HashMap<u32, Playtime> {
    let mut result: HashMap<u32, Playtime> = HashMap::new();
    // Um ficheiro truncado ainda da os valores lidos ate ao erro.
    let _ = vdf::visit(text, |path, key, value| {
        const PREFIX: [&str; 4] = ["Software", "Valve", "Steam", "apps"];
        let [_, software @ .., appid] = path else {
            return;
        };
        if software.len() != PREFIX.len()
            || !software
                .iter()
                .zip(PREFIX)
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
        {
            return;
        }
        let Ok(appid) = appid.parse::<u32>() else {
            return;
        };
        if key.eq_ignore_ascii_case("Playtime") {
            result.entry(appid).or_default().minutes = value.parse().ok();
        } else if key.eq_ignore_ascii_case("LastPlayed") {
            result.entry(appid).or_default().last_played = value.parse().ok().filter(|&t| t > 0);
        }
    });
    result
}

fn playtimes(root: &Path, active_user: Option<u32>) -> HashMap<u32, Playtime> {
    local_config(root, active_user)
        .and_then(|file| win::read_text(&file))
        .map(|text| parse_playtimes(&text))
        .unwrap_or_default()
}

/// Ficheiro mais recente entre os candidatos vistos ate agora.
#[derive(Default)]
struct Newest(Option<(bool, SystemTime, PathBuf)>);

impl Newest {
    /// `exact` (nome sem sufixo de idioma) ganha sempre a uma traducao.
    fn offer(&mut self, exact: bool, entry: &std::fs::DirEntry) {
        let time = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let better = self
            .0
            .as_ref()
            .is_none_or(|(e, t, _)| (exact, time) > (*e, *t));
        if better {
            self.0 = Some((exact, time, entry.path()));
        }
    }

    fn path(self) -> Option<PathBuf> {
        self.0.map(|(_, _, p)| p)
    }
}

/// A pasta onde o Steam instalado guarda a arte, se houver Steam.
pub fn art_cache() -> Option<PathBuf> {
    find_root().map(|root| root.join("appcache").join("librarycache"))
}

/// A arte de um jogo nessa pasta (so leitura), com a mesma escolha de ficheiros
/// que para um jogo instalado. Nao olha a contas nem a biblioteca.
pub fn find_art(cache: &Path, appid: u32) -> Art {
    let (mut wide, mut hero, mut icon) = (Newest::default(), Newest::default(), Newest::default());
    let app_dir = cache.join(appid.to_string());
    // Disposicao nova: <appid>\ficheiro ou <appid>\<hash>\ficheiro.
    let mut pending = vec![(app_dir, true)];
    while let Some((dir, top)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                if top {
                    pending.push((entry.path(), false));
                }
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let Some(stem) = name.strip_suffix(".jpg") else {
                continue;
            };
            if matches!(stem, "header" | "library_header") {
                wide.offer(true, &entry);
            } else if stem.starts_with("header_") || stem.starts_with("library_header_") {
                wide.offer(false, &entry);
            } else if stem == "library_hero" {
                hero.offer(true, &entry);
            } else if stem.starts_with("library_hero_") && !stem.ends_with("blur") {
                hero.offer(false, &entry);
            } else if top && stem.len() == 40 && stem.bytes().all(|b| b.is_ascii_hexdigit()) {
                icon.offer(true, &entry);
            }
        }
    }
    // Disposicao antiga: <appid>_ficheiro na raiz da cache.
    let flat = |suffix: &str| {
        let path = cache.join(format!("{appid}_{suffix}.jpg"));
        path.is_file().then_some(path)
    };
    Art {
        wide: wide.path().or_else(|| flat("header")),
        hero: hero.path().or_else(|| flat("library_hero")),
        icon: icon.path().or_else(|| flat("icon")),
        exe: None,
    }
}

/// Jogos com instalador proprio declaram so o tamanho do instalador. Valores
/// pequenos sao conferidos na pasta, que nesses casos e o numero certo.
fn real_size(declared: Option<u64>, dir: &Path) -> Option<u64> {
    const SUSPECT: u64 = 1 << 30;
    match declared {
        Some(size) if size >= SUSPECT => Some(size),
        _ => win::dir_size(dir).max(declared),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn manifest(appid: u32, name: &str, dir: &str, state: u32) -> String {
        format!(
            "\"AppState\"\n{{\n \"appid\" \"{appid}\"\n \"name\" \"{name}\"\n \"StateFlags\" \"{state}\"\n \"installdir\" \"{dir}\"\n \"SizeOnDisk\" \"1234\"\n \"LastPlayed\" \"0\"\n}}\n"
        )
    }

    #[test]
    fn scans_libraries_and_filters() {
        let temp = TempDir::new("steam");
        let root = temp.path().join("Steam");
        let second = temp.path().join("Lib2");
        let escaped = second.to_string_lossy().replace('\\', "\\\\");
        temp.write(
            "Steam/steamapps/libraryfolders.vdf",
            &format!("\"libraryfolders\" {{ \"0\" {{ \"path\" \"{escaped}\" }} }}"),
        );
        let apps = [
            ("Steam", 10, "Um Jogo", "Um", 4),
            (
                "Steam",
                228980,
                "Steamworks Common Redistributables",
                "Redist",
                4,
            ),
            ("Steam", 11, "Proton 99.0", "Proton", 4),
            ("Lib2", 20, "Atualizar", "Upd", 6),
            ("Lib2", 30, "A meio", "Half", 1026),
            ("Lib2", 40, "Sem pasta", "Gone", 4),
        ];
        for (lib, id, name, dir, state) in apps {
            temp.write(
                &format!("{lib}/steamapps/appmanifest_{id}.acf"),
                &manifest(id, name, dir, state),
            );
            if id != 40 {
                temp.dir(&format!("{lib}/steamapps/common/{dir}"));
            }
        }
        temp.write("Lib2/steamapps/appmanifest_99.acf", "\"AppState\" {");
        temp.write(
            "Steam/userdata/77/config/localconfig.vdf",
            r#""UserLocalConfigStore" { "Software" { "Valve" { "Steam" { "apps" {
                "10" { "Playtime" "90" "LastPlayed" "1700000000" } } } } } }"#,
        );

        let scan = scan_root(&root, None);
        let mut ids: Vec<&str> = scan.games.iter().map(|g| g.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["steam:10", "steam:20"]);
        assert_eq!(scan.problems, [Problem::SteamManifests { count: 1 }]);
        let game = scan.games.iter().find(|g| g.id == "steam:10").unwrap();
        assert_eq!(game.launcher_minutes, Some(90));
        assert_eq!(game.last_played, Some(1_700_000_000));
        assert_eq!(game.size_bytes, Some(1234));
        assert_eq!(
            game.launch,
            LaunchTarget::Uri("steam://rungameid/10".into())
        );
    }

    #[test]
    fn old_library_format() {
        let temp = TempDir::new("steam-old");
        let other = temp.path().join("Old");
        let escaped = other.to_string_lossy().replace('\\', "\\\\");
        temp.write(
            "steamapps/libraryfolders.vdf",
            &format!("LibraryFolders {{ TimeNextStatsReport 1 1 \"{escaped}\" }}"),
        );
        let dirs = library_dirs(temp.path(), &mut Vec::new());
        assert_eq!(dirs, [other, temp.path().to_path_buf()]);
    }

    #[test]
    fn install_dir_cannot_escape() {
        for dir in ["..", r"..\\x", "a/b", "C:"] {
            assert_eq!(parse_manifest(&manifest(1, "x", dir, 4)), None, "{dir}");
        }
    }

    #[test]
    fn playtime_only_from_the_apps_section() {
        let times = parse_playtimes(
            r#"c { software { valve { steam { Apps { "5" { "Playtime" "7" }
                "6" { "cloud" { "Playtime" "1" } } } } } } apps { "8" { "Playtime" "2" } } }"#,
        );
        assert_eq!(times.len(), 1);
        assert_eq!(times[&5].minutes, Some(7));
    }

    #[test]
    fn tool_rule() {
        assert!(is_tool(1, "Proton 10.0"));
        assert!(is_tool(1, "Steam Linux Runtime 4.0"));
        assert!(!is_tool(1, "Proton Pulse"));
        assert!(!is_tool(570, "Dota 2"));
    }

    #[test]
    fn art_in_both_layouts() {
        let temp = TempDir::new("art");
        temp.write("5_header.jpg", "x");
        temp.write("5_library_hero.jpg", "x");
        temp.write("5_icon.jpg", "x");
        let art = find_art(temp.path(), 5);
        assert_eq!(art.wide, Some(temp.path().join("5_header.jpg")));
        assert_eq!(art.icon, Some(temp.path().join("5_icon.jpg")));
        assert!(art.hero.is_some());

        let hash = "a".repeat(40);
        temp.write("6/abc/library_header.jpg", "x");
        temp.write("6/def/library_hero_blur.jpg", "x");
        temp.write("6/def/library_hero.jpg", "x");
        temp.write(&format!("6/{hash}.jpg"), "x");
        temp.write("6/library_600x900.jpg", "x");
        let art = find_art(temp.path(), 6);
        assert_eq!(
            art.wide,
            Some(temp.path().join("6").join("abc").join("library_header.jpg"))
        );
        assert_eq!(
            art.hero,
            Some(temp.path().join("6").join("def").join("library_hero.jpg"))
        );
        assert_eq!(
            art.icon,
            Some(temp.path().join("6").join(format!("{hash}.jpg")))
        );
    }
}

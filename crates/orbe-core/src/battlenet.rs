//! Jogos da Battle.net: `Agent\product.db` (protobuf), as entradas de
//! desinstalacao e, para o nome e a ultima vez, `Agent\aggregate.json`.
//! Nao se leem contas nem as pastas de definicoes dos jogos.
use crate::model::Problem;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::client::{self, Sizer};
use crate::model::{Game, LaunchTarget, LauncherId};
use crate::registry::{Registry, SystemRegistry, protocol_program, uninstall_entries};
use crate::{Scan, epic, win};

/// Identificador do produto, codigo de arranque, nome e executavel habitual.
/// O codigo distingue maiusculas; vazio quando nao se conhece nenhum.
const PRODUCTS: &[(&[&str], &str, &str, &str)] = &[
    (&["wow"], "WoW", "World of Warcraft", "Wow.exe"),
    (&["wowf"], "WoWF", "World of Warcraft Forever", "Wow.exe"),
    (
        &["wow_classic"],
        "WoWC",
        "World of Warcraft Classic",
        "WowClassic.exe",
    ),
    (
        &["wow_classic_era"],
        "",
        "World of Warcraft Classic Era",
        "WowClassic.exe",
    ),
    (
        &["wow_anniversary", "wow_classic_anniversary"],
        "",
        "World of Warcraft Classic Anniversary",
        "WowClassic.exe",
    ),
    (
        &["wow_classic_titan"],
        "",
        "World of Warcraft Classic Titan Reforged",
        "WowClassic.exe",
    ),
    (
        &["wowt", "wow_ptr"],
        "",
        "World of Warcraft (PTR)",
        "WowT.exe",
    ),
    (&["wow_beta"], "", "World of Warcraft (Beta)", "WowB.exe"),
    (
        &["wow_classic_ptr"],
        "",
        "World of Warcraft Classic (PTR)",
        "WowClassicT.exe",
    ),
    (&["d3", "diablo3"], "D3", "Diablo III", "Diablo III64.exe"),
    (&["osi"], "OSI", "Diablo II: Resurrected", "D2R.exe"),
    (&["fenris", "fen"], "Fen", "Diablo IV", "Diablo IV.exe"),
    (&["anbs"], "ANBS", "Diablo Immortal", "DiabloImmortal.exe"),
    (&["d1"], "D1", "Diablo", ""),
    (&["s1"], "S1", "StarCraft", "StarCraft.exe"),
    (&["s2"], "S2", "StarCraft II", ""),
    (
        &["hsb", "hs_beta", "wtcg"],
        "WTCG",
        "Hearthstone",
        "Hearthstone.exe",
    ),
    (&["hero", "heroes"], "Hero", "Heroes of the Storm", ""),
    (
        &["pro", "prometheus"],
        "Pro",
        "Overwatch 2",
        "Overwatch.exe",
    ),
    (&["w1", "w1bn"], "W1", "Warcraft: Orcs & Humans", ""),
    (&["w1r"], "W1R", "Warcraft: Remastered", "Warcraft.exe"),
    (&["w2", "w2bn"], "W2", "Warcraft II: Battle.net Edition", ""),
    (
        &["w2r"],
        "W2R",
        "Warcraft II: Remastered",
        "Warcraft II.exe",
    ),
    (&["w3"], "W3", "Warcraft III: Reforged", "Warcraft III.exe"),
    (&["gry", "gryphon"], "GRY", "Warcraft Rumble", ""),
    (
        &["viper", "vipr"],
        "VIPR",
        "Call of Duty: Black Ops 4",
        "BlackOps4.exe",
    ),
    (
        &["odin"],
        "ODIN",
        "Call of Duty: Modern Warfare",
        "ModernWarfare.exe",
    ),
    (
        &["lazarus", "lazr"],
        "LAZR",
        "Call of Duty: Modern Warfare 2 Campaign Remastered",
        "MW2CR.exe",
    ),
    (
        &["zeus"],
        "ZEUS",
        "Call of Duty: Black Ops Cold War",
        "BlackOpsColdWar.exe",
    ),
    (&["fore"], "FORE", "Call of Duty: Vanguard", "Vanguard.exe"),
    (&["auks"], "AUKS", "Call of Duty", "cod.exe"),
    (
        &["pinta", "pnta"],
        "PNTA",
        "Call of Duty: Modern Warfare III",
        "",
    ),
    (
        &["wlby"],
        "WLBY",
        "Crash Bandicoot 4: It's About Time",
        "CrashBandicoot4.exe",
    ),
    (&["rtro"], "RTRO", "Blizzard Arcade Collection", ""),
    (&["aris"], "ARIS", "DOOM: The Dark Ages", ""),
    (&["scor", "scorpio"], "SCOR", "Sea of Thieves", ""),
    (&["ark", "arkansas"], "ARK", "The Outer Worlds 2", ""),
    (
        &["lbra", "libra"],
        "LBRA",
        "Tony Hawk's Pro Skater 3 + 4",
        "",
    ),
    (&["aqua"], "AQUA", "Avowed", ""),
];

type Product = (
    &'static [&'static str],
    &'static str,
    &'static str,
    &'static str,
);

fn product(code: &str, uid: &str) -> Option<&'static Product> {
    [code, uid].iter().find_map(|wanted| {
        PRODUCTS
            .iter()
            .find(|p| p.0.iter().any(|id| id.eq_ignore_ascii_case(wanted)))
    })
}

/// O cliente, o agente e as suas pecas.
fn is_client(uid: &str) -> bool {
    let uid = uid.to_ascii_lowercase();
    uid == "bna"
        || ["agent", "battle.net", "bdk"]
            .iter()
            .any(|p| uid.starts_with(p))
}

enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

/// Leitor minimo de protobuf: devolve os campos ate ao primeiro erro.
fn fields(mut data: &[u8]) -> Vec<(u64, Field<'_>)> {
    fn varint(data: &mut &[u8]) -> Option<u64> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let (&byte, rest) = data.split_first()?;
            *data = rest;
            value |= u64::from(byte & 0x7f) << shift;
            if byte < 0x80 {
                return Some(value);
            }
        }
        None
    }
    fn take<'a>(data: &mut &'a [u8], len: u64) -> Option<&'a [u8]> {
        let (head, rest) = data.split_at_checked(usize::try_from(len).ok()?)?;
        *data = rest;
        Some(head)
    }
    let mut found = Vec::new();
    while !data.is_empty() {
        let field = (|| {
            let key = varint(&mut data)?;
            let value = match key & 7 {
                0 => Field::Number(varint(&mut data)?),
                1 => Field::Bytes(take(&mut data, 8)?),
                2 => {
                    let len = varint(&mut data)?;
                    Field::Bytes(take(&mut data, len)?)
                }
                5 => Field::Bytes(take(&mut data, 4)?),
                _ => return None,
            };
            Some((key >> 3, value))
        })();
        match field {
            Some(field) => found.push(field),
            None => break,
        }
    }
    found
}

fn message(data: &[u8], number: u64) -> Option<&[u8]> {
    fields(data).into_iter().find_map(|field| match field {
        (n, Field::Bytes(bytes)) if n == number => Some(bytes),
        _ => None,
    })
}

fn string(data: &[u8], number: u64) -> Option<&str> {
    message(data, number)
        .and_then(|b| std::str::from_utf8(b).ok())
        .filter(|s| !s.is_empty())
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
struct Install {
    uid: String,
    code: String,
    /// Pasta comum, partilhada pelas variantes do mesmo jogo.
    root: String,
    /// Subpasta da variante, como `_retail_`.
    flavor: String,
}

/// `ProductDb.product_install` (1): uid (1), codigo (2), definicoes (3: pasta 1,
/// variante 13) e estado (4: base 1: instalado 1).
fn parse_database(data: &[u8]) -> Vec<Install> {
    fields(data)
        .into_iter()
        .filter_map(|field| match field {
            (1, Field::Bytes(entry)) => Some(entry),
            _ => None,
        })
        .filter_map(|entry| {
            let settings = message(entry, 3)?;
            let base = message(entry, 4).and_then(|state| message(state, 1));
            let missing = base.is_some_and(|base| {
                fields(base)
                    .iter()
                    .any(|f| matches!(f, (1, Field::Number(0))))
            });
            if missing {
                return None;
            }
            Some(Install {
                uid: string(entry, 1)?.to_string(),
                code: string(entry, 2).unwrap_or_default().to_string(),
                root: string(settings, 1)?.to_string(),
                flavor: string(settings, 13).unwrap_or_default().to_string(),
            })
        })
        .collect()
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Aggregate {
    installed: Vec<Known>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Known {
    product_id: String,
    name: String,
    last_played_timestamp: i64,
    icon_path: String,
}

/// O que as entradas de desinstalacao dizem de um produto.
#[derive(Debug, Default)]
struct Registered {
    name: String,
    location: String,
    icon: String,
}

/// `--uid=osi` na linha do desinstalador da Blizzard.
fn uid_of(command: &str) -> Option<&str> {
    let rest = command.split_once("--uid=")?.1;
    rest.split([' ', '"'])
        .next()
        .filter(|u| epic::is_safe_id(u))
}

pub(crate) fn scan() -> Scan {
    let data = std::env::var_os("ProgramData").map(PathBuf::from);
    let programs = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
    scan_with(
        &SystemRegistry,
        data.map(|d| d.join(r"Battle.net\Agent")).as_deref(),
        programs.as_deref(),
    )
}

fn client_exe(registry: &dyn Registry, programs: Option<&Path>) -> Option<PathBuf> {
    let registered = uninstall_entries(registry, |key, _| key == "Battle.net")
        .iter()
        .find_map(|e| {
            client::local_dir(&e.location)
                .map(|dir| dir.join("Battle.net.exe"))
                .filter(|p| p.is_file())
        });
    registered
        .or_else(|| client::local_file(&protocol_program(registry, "battlenet")?))
        .or_else(|| {
            let exe = programs?.join(r"Battle.net\Battle.net.exe");
            exe.is_file().then_some(exe)
        })
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("Battle.net.exe"))
        })
}

pub(crate) fn scan_with(
    registry: &dyn Registry,
    agent: Option<&Path>,
    programs: Option<&Path>,
) -> Scan {
    let client = client_exe(registry, programs);
    let mut problems = Vec::new();

    let mut registered: HashMap<String, Registered> = HashMap::new();
    for entry in uninstall_entries(registry, |_, publisher| {
        let publisher = publisher.to_ascii_lowercase();
        publisher.contains("blizzard") || publisher.contains("activision")
    }) {
        if let Some(uid) = uid_of(&entry.command).filter(|u| !is_client(u)) {
            registered.insert(
                uid.to_ascii_lowercase(),
                Registered {
                    name: entry.name,
                    location: entry.location,
                    icon: entry.icon,
                },
            );
        }
    }

    let mut installs = Vec::new();
    let database = agent.map(|a| a.join("product.db")).filter(|f| f.is_file());
    if let Some(file) = database {
        let data = std::fs::metadata(&file)
            .ok()
            .filter(|m| m.len() < 16 * 1024 * 1024)
            .and_then(|_| std::fs::read(&file).ok());
        installs = data.map(|d| parse_database(&d)).unwrap_or_default();
        if installs.is_empty() {
            problems.push(Problem::BattleNetList);
        }
    }
    // O que so o registo conhece (ou tudo, sem `product.db`).
    for (uid, entry) in &registered {
        if !installs.iter().any(|i| i.uid.eq_ignore_ascii_case(uid)) {
            installs.push(Install {
                uid: uid.clone(),
                code: uid.clone(),
                root: entry.location.clone(),
                flavor: String::new(),
            });
        }
    }
    installs.retain(|i| epic::is_safe_id(&i.uid) && !is_client(&i.uid));

    let known: Aggregate = agent
        .and_then(|a| win::read_text(&a.join("aggregate.json")))
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();

    // Quantas variantes partilham cada pasta.
    let mut shared: HashMap<String, usize> = HashMap::new();
    for install in &installs {
        if let Some(root) = client::local_dir(&install.root) {
            *shared.entry(crate::folder_key(&root)).or_default() += 1;
        }
    }

    let sizer = Sizer::new();
    let mut games: Vec<Game> = Vec::new();
    let mut orphans = 0usize;
    for install in installs {
        let Some(root) = client::local_dir(&install.root) else {
            continue;
        };
        let Some(client) = client.as_deref() else {
            orphans += 1;
            continue;
        };
        let flavor = Some(install.flavor.as_str())
            .filter(|f| f.starts_with('_'))
            .and_then(|f| client::inside(&root, f))
            .filter(|p| p.is_dir());
        // Variantes na mesma pasta: cada uma fica com a sua, para as distinguir.
        let dir = match &flavor {
            Some(flavor) if shared.get(&crate::folder_key(&root)) > Some(&1) => flavor.clone(),
            _ => root.clone(),
        };
        let product = product(&install.code, &install.uid);
        let entry = registered.get(&install.uid.to_ascii_lowercase());
        let aggregate = known.installed.iter().find(|k| {
            k.product_id.eq_ignore_ascii_case(&install.uid)
                || k.product_id.eq_ignore_ascii_case(&install.code)
        });
        let Some(name) = product
            .map(|p| p.2.to_string())
            .or_else(|| client::clean_name(&aggregate?.name))
            .or_else(|| client::clean_name(&entry?.name))
            .or_else(|| client::folder_name(&root))
        else {
            continue;
        };
        let launch = match product.map(|p| p.1).filter(|code| !code.is_empty()) {
            Some(code) => LaunchTarget::Exe {
                exe: client.to_path_buf(),
                args: vec![format!("--exec=launch {code}")],
                dir: client.parent().unwrap_or(&root).to_path_buf(),
            },
            // Sem codigo conhecido: abre a pagina do jogo no cliente.
            None => LaunchTarget::Uri(format!("battlenet://game/{}", install.uid)),
        };
        let within = |path: &PathBuf| path.starts_with(&root) && client::is_exe(path);
        let exe = entry
            .and_then(|e| client::icon_file(&e.icon))
            .filter(&within)
            .or_else(|| {
                let name = product?.3;
                let folder = flavor.as_deref().unwrap_or(&root);
                client::exe_inside(folder, name).filter(|_| !name.is_empty())
            })
            .or_else(|| client::local_file(&aggregate?.icon_path).filter(&within))
            .or_else(|| client::guess_exe(flavor.as_deref().unwrap_or(&root)));
        let id = format!("battlenet:{}", install.uid);
        if games.iter().any(|g| g.id == id) {
            continue;
        }
        let mut game = client::game(LauncherId::BattleNet, id, name, dir, launch, exe, &sizer);
        game.last_played = aggregate
            .map(|k| k.last_played_timestamp / 1000)
            .filter(|&t| t > 0);
        games.push(game);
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
    use crate::testutil::{FakeRegistry, TempDir};

    fn varint(mut value: u64, out: &mut Vec<u8>) {
        while value >= 0x80 {
            out.push(value as u8 | 0x80);
            value >>= 7;
        }
        out.push(value as u8);
    }

    fn bytes(number: u64, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        varint(number << 3 | 2, &mut out);
        varint(data.len() as u64, &mut out);
        out.extend_from_slice(data);
        out
    }

    fn entry(uid: &str, root: &Path, flavor: &str, installed: u8) -> Vec<u8> {
        let settings = [
            bytes(1, root.to_string_lossy().replace('\\', "/").as_bytes()),
            bytes(13, flavor.as_bytes()),
        ]
        .concat();
        let base = [0x08, installed];
        let data = [
            bytes(1, uid.as_bytes()),
            bytes(2, uid.as_bytes()),
            bytes(3, &settings),
            bytes(4, &bytes(1, &base)),
        ]
        .concat();
        bytes(1, &data)
    }

    fn setup(temp: &TempDir) -> (FakeRegistry, PathBuf) {
        let mut registry = FakeRegistry::default();
        temp.write("Cliente/Battle.net.exe", "x");
        let uninstall = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
        let key = format!(r"{uninstall}\Battle.net");
        registry.set(
            &key,
            "InstallLocation",
            &temp.path().join("Cliente").to_string_lossy(),
        );
        registry.set(&key, "Publisher", "Blizzard Entertainment");
        let d2r = temp.dir("Jogos/Diablo Ímpar");
        let exe = temp.write("Jogos/Diablo Ímpar/D2R.exe", "x");
        let key = format!(r"{uninstall}\Diablo II Resurrected");
        registry.set(&key, "Publisher", "Blizzard Entertainment");
        registry.set(&key, "DisplayName", "Diablo II Resurrected");
        registry.set(&key, "InstallLocation", &d2r.to_string_lossy());
        registry.set(&key, "DisplayIcon", &exe.to_string_lossy());
        registry.set(
            &key,
            "UninstallString",
            r#""C:\x\Blizzard Uninstaller.exe" --uid=osi --x"#,
        );
        temp.write("Jogos/WoW/_retail_/Wow.exe", "x");
        temp.write("Jogos/WoW/_classic_era_/WowClassic.exe", "x");
        (registry, d2r)
    }

    #[test]
    fn reads_the_database_and_skips_the_client() {
        let temp = TempDir::new("bnet");
        let (registry, d2r) = setup(&temp);
        let wow = temp.path().join("Jogos").join("WoW");
        let agent = temp.dir("Agent");
        let database = [
            entry("agent", &agent, "", 1),
            entry("battle.net", &temp.path().join("Cliente"), "", 1),
            entry("osi", &d2r, "", 1),
            entry("wow", &wow, "_retail_", 1),
            entry("wow_classic_era", &wow, "_classic_era_", 1),
            entry("fenris", &temp.path().join("sumiu"), "", 1),
            entry("w3", &d2r, "", 0),
        ]
        .concat();
        std::fs::write(agent.join("product.db"), database).unwrap();
        temp.write(
            "Agent/aggregate.json",
            r#"{"installed":[{"product_id":"osi","name":"x","last_played_timestamp":1797878703000}]}"#,
        );
        let scan = scan_with(&registry, Some(&agent), None);
        assert!(scan.installed && scan.problems.is_empty());
        let mut ids: Vec<&str> = scan.games.iter().map(|g| g.id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(
            ids,
            [
                "battlenet:osi",
                "battlenet:wow",
                "battlenet:wow_classic_era"
            ]
        );
        let game = |id: &str| scan.games.iter().find(|g| g.id == id).unwrap();
        let osi = game("battlenet:osi");
        assert_eq!(osi.name, "Diablo II: Resurrected");
        assert_eq!(osi.last_played, Some(1_797_878_703));
        assert_eq!(osi.art.exe, Some(d2r.join("D2R.exe")));
        let LaunchTarget::Exe { args, .. } = &osi.launch else {
            panic!("esperava um programa");
        };
        assert_eq!(args, &["--exec=launch OSI"]);
        assert_eq!(game("battlenet:wow").install_dir, wow.join("_retail_"));
        assert_eq!(
            game("battlenet:wow_classic_era").launch,
            LaunchTarget::Uri("battlenet://game/wow_classic_era".into())
        );
    }

    #[test]
    fn corrupt_database_falls_back_to_the_registry() {
        let temp = TempDir::new("bnet-bad");
        let (registry, _) = setup(&temp);
        let agent = temp.dir("Agent");
        std::fs::write(agent.join("product.db"), [0x0a, 0xff, 0xff, 0x07, 1]).unwrap();
        temp.write("Agent/aggregate.json", "{nao");
        let scan = scan_with(&registry, Some(&agent), None);
        assert!(!scan.problems.is_empty());
        assert_eq!(scan.games.len(), 1);
        assert_eq!(scan.games[0].id, "battlenet:osi");
        // Sem cliente, nao ha como abrir.
        let scan = scan_with(&FakeRegistry::default(), Some(&agent), None);
        assert!(!scan.installed && scan.games.is_empty());
    }

    #[test]
    fn any_bytes_are_tolerated() {
        for length in 0..64u8 {
            let data: Vec<u8> = (0..length).map(|i| i.wrapping_mul(37)).collect();
            parse_database(&data);
        }
    }
}

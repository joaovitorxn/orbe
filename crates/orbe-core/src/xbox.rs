//! Jogos Xbox / Game Pass: pacotes do Windows que trazem `MicrosoftGame.config`.
//!
//! As pastas `XboxGames` dao os ficheiros reais; a API de pacotes diz o que
//! esta de facto instalado para este utilizador e como o abrir.
use crate::model::Problem;
use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use windows::ApplicationModel::Package;
use windows::Management::Deployment::PackageManager;
use windows::core::HSTRING;

use crate::model::{Art, Game, LaunchTarget, LauncherId};
use crate::{Scan, win};

const CONFIG: &str = "MicrosoftGame.config";

#[derive(Debug, Default, Clone)]
struct Config {
    identity: String,
    publisher: String,
    executable_ids: Vec<String>,
    display_name: Option<String>,
    splash: Option<String>,
    logo_480: Option<String>,
    logo_150: Option<String>,
    logo_44: Option<String>,
    store_logo: Option<String>,
}

/// Pasta `<XboxGames>\<jogo>\Content` com a respetiva configuracao.
#[derive(Debug)]
struct Folder {
    content: PathBuf,
    name: String,
    config: Config,
}

#[derive(Debug, Default)]
struct App {
    aumid: String,
    display_name: Option<String>,
}

#[derive(Debug, Default)]
struct Installed {
    family: String,
    display_name: Option<String>,
    apps: Vec<App>,
    install_dir: PathBuf,
}

pub(crate) fn scan() -> Scan {
    let roots = game_roots(&win::local_drives());
    let folders = game_folders(&roots);
    match installed_games(&folders) {
        Ok((games, has_xbox_app)) => Scan {
            installed: has_xbox_app || !games.is_empty() || !roots.is_empty(),
            games,
            problems: Vec::new(),
        },
        Err(error) => Scan {
            installed: !roots.is_empty(),
            games: Vec::new(),
            problems: vec![Problem::XboxPackages {
                error: error.message().to_string(),
            }],
        },
    }
}

/// Le o formato de `.GamingRoot`: "RGBX", contagem e caminhos UTF-16.
fn parse_gaming_root(bytes: &[u8]) -> Vec<String> {
    let Some(rest) = bytes.strip_prefix(b"RGBX") else {
        return Vec::new();
    };
    let Some((count, data)) = rest.split_first_chunk::<4>() else {
        return Vec::new();
    };
    let units: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&c| u16::from_le_bytes(c))
        .collect();
    units
        .split(|&c| c == 0)
        .filter(|s| !s.is_empty())
        .take(u32::from_le_bytes(*count) as usize)
        .map(String::from_utf16_lossy)
        .collect()
}

/// Um caminho relativo simples, sem `..` nem letra de disco.
fn is_inside(relative: &str) -> bool {
    !relative.is_empty()
        && Path::new(relative)
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

fn game_roots(drives: &[PathBuf]) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for drive in drives {
        let file = drive.join(".GamingRoot");
        let listed: Vec<PathBuf> = std::fs::metadata(&file)
            .ok()
            .filter(|m| m.len() < 65_536)
            .and_then(|_| std::fs::read(&file).ok())
            .map(|b| parse_gaming_root(&b))
            .unwrap_or_default()
            .into_iter()
            .map(|p| p.trim_start_matches('\\').to_string())
            .filter(|p| is_inside(p))
            .map(|p| drive.join(p))
            .filter(|p| p.is_dir())
            .collect();
        if listed.is_empty() {
            let fallback = drive.join("XboxGames");
            if fallback.is_dir() {
                roots.push(fallback);
            }
        } else {
            roots.extend(listed);
        }
    }
    roots
}

fn game_folders(roots: &[PathBuf]) -> Vec<Folder> {
    roots
        .iter()
        .filter_map(|root| std::fs::read_dir(root).ok())
        .flat_map(|entries| entries.flatten())
        .filter_map(|entry| {
            let content = entry.path().join("Content");
            let config = read_config(&content)?;
            Some(Folder {
                content,
                name: entry.file_name().to_string_lossy().into_owned(),
                config,
            })
        })
        .collect()
}

fn read_config(dir: &Path) -> Option<Config> {
    parse_config(&win::read_text(&dir.join(CONFIG))?)
}

fn parse_config(xml: &str) -> Option<Config> {
    let doc = roxmltree::Document::parse(xml).ok()?;
    let mut config = Config::default();
    for node in doc.descendants().filter(|n| n.is_element()) {
        let attr = |name: &str| {
            node.attribute(name)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
        };
        match node.tag_name().name() {
            "Identity" => {
                config.identity = attr("Name").unwrap_or_default();
                config.publisher = attr("Publisher").unwrap_or_default();
            }
            "Executable" => config.executable_ids.extend(attr("Id")),
            "ShellVisuals" => {
                config.display_name = attr("DefaultDisplayName");
                config.splash = attr("SplashScreenImage");
                config.logo_480 = attr("Square480x480Logo");
                config.logo_150 = attr("Square150x150Logo");
                config.logo_44 = attr("Square44x44Logo");
                config.store_logo = attr("StoreLogo");
            }
            _ => {}
        }
    }
    (!config.identity.is_empty()).then_some(config)
}

/// Identificadores das aplicacoes declaradas em `appxmanifest.xml`.
fn manifest_app_ids(xml: &str) -> Vec<String> {
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return Vec::new();
    };
    doc.descendants()
        .filter(|n| n.tag_name().name() == "Application")
        .filter_map(|n| n.attribute("Id"))
        .map(str::to_string)
        .collect()
}

fn text(value: windows::core::Result<HSTRING>) -> Option<String> {
    value
        .ok()
        .map(|s| s.to_string_lossy())
        .filter(|s| !s.is_empty())
}

fn installed_path(package: &Package) -> Option<PathBuf> {
    text(package.InstalledPath()).map(PathBuf::from)
}

fn app_entries(package: &Package, family: &str, install_dir: &Path) -> Vec<App> {
    let mut apps: Vec<App> = package
        .GetAppListEntries()
        .map(|entries| {
            entries
                .into_iter()
                .filter_map(|entry| {
                    Some(App {
                        aumid: text(entry.AppUserModelId())?,
                        display_name: text(entry.DisplayInfo().and_then(|i| i.DisplayName())),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    if apps.is_empty()
        && let Some(xml) = win::read_text(&install_dir.join("appxmanifest.xml"))
    {
        apps = manifest_app_ids(&xml)
            .into_iter()
            .map(|id| App {
                aumid: format!("{family}!{id}"),
                display_name: None,
            })
            .collect();
    }
    apps
}

/// Unidade onde os ficheiros estao realmente (segue a juncao do `WindowsApps`).
fn drive_of(path: &Path) -> Option<char> {
    let real = std::fs::canonicalize(path).ok()?;
    win::simplify(&real)
        .chars()
        .next()
        .map(|c| c.to_ascii_uppercase())
}

/// A pasta `XboxGames` do pacote; havendo restos noutro disco, a do mesmo disco.
fn folder_for<'a>(
    folders: &'a [Folder],
    identity: &str,
    publisher: &str,
    installed: &Path,
) -> Option<&'a Folder> {
    let matches: Vec<&Folder> = folders
        .iter()
        .filter(|f| {
            f.config.identity.eq_ignore_ascii_case(identity)
                && (f.config.publisher.is_empty() || f.config.publisher == publisher)
        })
        .collect();
    if matches.len() > 1 {
        let drive = drive_of(installed);
        if let Some(same) = matches.iter().find(|f| drive_of(&f.content) == drive) {
            return Some(same);
        }
    }
    matches.first().copied()
}

/// Devolve os jogos e se a aplicacao Xbox esta presente.
fn installed_games(folders: &[Folder]) -> windows::core::Result<(Vec<Game>, bool)> {
    let manager = PackageManager::new()?;
    // Utilizador atual (SID vazio): nao precisa de administrador.
    let packages = manager.FindPackagesByUserSecurityId(&HSTRING::new())?;
    let mut games = Vec::new();
    let mut seen = HashSet::new();
    let mut has_xbox_app = false;
    for package in packages {
        if package.IsFramework().unwrap_or(false)
            || package.IsResourcePackage().unwrap_or(false)
            || package.IsBundle().unwrap_or(false)
            || package.IsOptional().unwrap_or(false)
        {
            continue;
        }
        let Ok(id) = package.Id() else { continue };
        let (Some(identity), Some(family)) = (text(id.Name()), text(id.FamilyName())) else {
            continue;
        };
        has_xbox_app |= identity == "Microsoft.GamingApp";
        let publisher = text(id.Publisher()).unwrap_or_default();
        let Some(installed) = installed_path(&package) else {
            continue;
        };
        let folder = folder_for(folders, &identity, &publisher, &installed);
        // Fora de XboxGames so conta o que traz a configuracao do GDK.
        let config = match folder {
            Some(f) => f.config.clone(),
            None => match read_config(&installed) {
                Some(config) => config,
                None => continue,
            },
        };
        let install_dir = folder.map_or_else(|| installed.clone(), |f| f.content.clone());
        let info = Installed {
            apps: app_entries(&package, &family, &install_dir),
            display_name: text(package.DisplayName()),
            family,
            install_dir,
        };
        let fallback = folder.map_or(identity.as_str(), |f| f.name.as_str());
        if let Some(game) = to_game(info, &config, fallback)
            && seen.insert(game.id.clone())
        {
            games.push(game);
        }
    }
    Ok((games, has_xbox_app))
}

fn readable(name: Option<&str>) -> Option<&str> {
    name.map(str::trim)
        .filter(|n| !n.is_empty() && !n.to_ascii_lowercase().starts_with("ms-resource"))
}

/// `None` para pacotes sem aplicacao que se possa abrir (DLC, dados).
fn to_game(info: Installed, config: &Config, fallback: &str) -> Option<Game> {
    let preferred = info.apps.iter().find(|app| {
        app.aumid
            .rsplit_once('!')
            .is_some_and(|(_, id)| config.executable_ids.iter().any(|e| e == id))
    });
    let app = preferred.or_else(|| info.apps.first())?;
    let name = readable(app.display_name.as_deref())
        .or_else(|| readable(info.display_name.as_deref()))
        .or_else(|| readable(config.display_name.as_deref()))
        .unwrap_or(fallback)
        .to_string();
    Some(Game {
        id: format!("xbox:{}", info.family),
        launcher: LauncherId::Xbox,
        name,
        size_bytes: win::dir_size(&info.install_dir).filter(|&s| s > 0),
        last_played: None,
        launcher_minutes: None,
        launch: LaunchTarget::Aumid(app.aumid.clone()),
        art: find_art(&info.install_dir, config),
        install_dir: info.install_dir,
    })
}

fn find_art(dir: &Path, config: &Config) -> Art {
    let pick = |names: &[&Option<String>]| {
        names
            .iter()
            .filter_map(|n| n.as_deref())
            .find_map(|n| largest_variant(dir, n))
    };
    let splash = pick(&[&config.splash]);
    Art {
        wide: splash.clone(),
        hero: splash,
        icon: pick(&[
            &config.logo_480,
            &config.logo_150,
            &config.logo_44,
            &config.store_logo,
        ]),
        exe: None,
    }
}

/// Largura x altura lidas do cabecalho PNG.
fn png_area(path: &Path) -> Option<u64> {
    let mut header = [0u8; 24];
    File::open(path).ok()?.read_exact(&mut header).ok()?;
    if !header.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let number = |at: usize| {
        u32::from_be_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]])
    };
    Some(u64::from(number(16)) * u64::from(number(20)))
}

/// Entre `Logo.png`, `Logo.scale-200.png`, `Logo.targetsize-256.png`, etc.,
/// escolhe a maior imagem. As variantes de alto contraste ficam de fora.
fn largest_variant(dir: &Path, relative: &str) -> Option<PathBuf> {
    if !is_inside(relative) {
        return None;
    }
    let base = dir.join(relative);
    let stem = base.file_stem()?.to_str()?.to_ascii_lowercase();
    let extension = base.extension()?.to_str()?.to_ascii_lowercase();
    let qualified = format!("{stem}.");
    let suffix = format!(".{extension}");
    std::fs::read_dir(base.parent()?)
        .ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let plain = name == format!("{stem}{suffix}");
            let variant = name.starts_with(&qualified)
                && name.ends_with(&suffix)
                && !name.contains("contrast");
            if !(plain || variant) || !entry.file_type().is_ok_and(|t| t.is_file()) {
                return None;
            }
            let path = entry.path();
            let area = png_area(&path).unwrap_or(0);
            // Em caso de empate, o ficheiro sem qualificadores.
            Some((area, plain, path))
        })
        .max()
        .map(|(_, _, path)| path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    const XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Game configVersion="1">
  <Identity Name="Studio.Jogo" Publisher="CN=Studio" Version="1.0.0.0"/>
  <ExecutableList><Executable Name="jogo.exe" Id="Game"/></ExecutableList>
  <ShellVisuals DefaultDisplayName="Jogo da Config" Square150x150Logo="img\Logo.png"
     Square44x44Logo="Small.png" SplashScreenImage="Splash.png" StoreLogo="Store.png"/>
</Game>"#;

    #[test]
    fn gaming_root_format() {
        let mut bytes = b"RGBX\x01\0\0\0".to_vec();
        bytes.extend("XboxGames\0".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(parse_gaming_root(&bytes), ["XboxGames"]);
        assert!(parse_gaming_root(b"RGB").is_empty());
        assert!(parse_gaming_root(b"RGBX\x01").is_empty());
    }

    #[test]
    fn roots_from_gaming_root_or_fallback() {
        let temp = TempDir::new("roots");
        let listed = temp.dir("a/Jogos");
        temp.dir("a/XboxGames");
        let mut bytes = b"RGBX\x01\0\0\0".to_vec();
        bytes.extend("Jogos\0".encode_utf16().flat_map(u16::to_le_bytes));
        std::fs::write(temp.path().join("a").join(".GamingRoot"), bytes).unwrap();
        let fallback = temp.dir("b/XboxGames");
        temp.dir("c");
        let drives = ["a", "b", "c"].map(|d| temp.path().join(d));
        assert_eq!(game_roots(&drives), [listed, fallback]);
    }

    #[test]
    fn config_and_folders() {
        let temp = TempDir::new("folders");
        temp.write("root/Meu Jogo/Content/MicrosoftGame.config", XML);
        temp.dir("root/GameSave/pgs");
        temp.dir("root/Shaders");
        let folders = game_folders(&[temp.path().join("root")]);
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].name, "Meu Jogo");
        let config = &folders[0].config;
        assert_eq!(config.identity, "Studio.Jogo");
        assert_eq!(config.executable_ids, ["Game"]);
        assert_eq!(config.display_name.as_deref(), Some("Jogo da Config"));
        let found = folder_for(&folders, "studio.jogo", "CN=Studio", temp.path());
        assert!(found.is_some());
        assert!(folder_for(&folders, "Studio.Jogo", "CN=Outro", temp.path()).is_none());
    }

    #[test]
    fn manifest_applications() {
        let ids = manifest_app_ids(
            r#"<Package xmlns="http://x"><Applications><Application Id="Game"/></Applications></Package>"#,
        );
        assert_eq!(ids, ["Game"]);
    }

    fn installed(dir: &Path, names: [Option<&str>; 2], ids: &[&str]) -> Installed {
        Installed {
            family: "Studio.Jogo_abc".into(),
            display_name: names[1].map(Into::into),
            apps: ids
                .iter()
                .map(|id| App {
                    aumid: format!("Studio.Jogo_abc!{id}"),
                    display_name: names[0].map(Into::into),
                })
                .collect(),
            install_dir: dir.to_path_buf(),
        }
    }

    #[test]
    fn name_fallbacks_and_app_choice() {
        let temp = TempDir::new("names");
        temp.write("jogo.exe", "abcd");
        let config = parse_config(XML).unwrap();
        let game = |names, ids| to_game(installed(temp.path(), names, ids), &config, "Pasta");

        let found = game([Some("Do Windows"), Some("Pacote")], &["Tool", "Game"]).unwrap();
        assert_eq!(found.name, "Do Windows");
        assert_eq!(
            found.launch,
            LaunchTarget::Aumid("Studio.Jogo_abc!Game".into())
        );
        assert_eq!(found.size_bytes, Some(4));

        let found = game([Some("ms-resource:AppName"), Some("Pacote")], &["Game"]).unwrap();
        assert_eq!(found.name, "Pacote");
        let found = game([None, Some("ms-resource://x")], &["Game"]).unwrap();
        assert_eq!(found.name, "Jogo da Config");
        let bare = Config::default();
        let found = to_game(installed(temp.path(), [None, None], &["X"]), &bare, "Pasta");
        assert_eq!(found.unwrap().name, "Pasta");

        assert!(game([None, None], &[]).is_none(), "DLC sem aplicacao");
    }

    fn png(temp: &TempDir, name: &str, side: u32) -> PathBuf {
        let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        bytes.extend(side.to_be_bytes());
        bytes.extend(side.to_be_bytes());
        let path = temp.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn largest_logo_variant() {
        let temp = TempDir::new("logos");
        png(&temp, "img/Logo.png", 150);
        let best = png(&temp, "img/Logo.scale-400.png", 600);
        png(&temp, "img/Logo.contrast-black_scale-400.png", 900);
        png(&temp, "img/LogoOutro.png", 999);
        assert_eq!(largest_variant(temp.path(), r"img\Logo.png"), Some(best));
        assert_eq!(largest_variant(temp.path(), r"..\Logo.png"), None);
        assert_eq!(largest_variant(temp.path(), "Falta.png"), None);
    }
}

//! Jogos que o utilizador junta a mao: um `.exe` (ou um atalho) e um nome.
//! Nunca apaga nem altera o ficheiro apontado.

use std::path::{Path, PathBuf};

use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, WIN32_FIND_DATAW,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
use windows::core::{Interface, PCWSTR};

use crate::launch::{is_local, is_shell};
use crate::model::{Art, Game, LaunchTarget, LauncherId};
use crate::win::{self, wide};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedGame {
    pub id: String,
    pub name: String,
    pub exe: PathBuf,
    /// A linha de parametros, como o utilizador a escreveu.
    pub args: String,
    /// Nome do ficheiro da capa na pasta de capas do Orbe.
    pub cover: Option<String>,
    pub added: i64,
}

/// O mesmo caminho da sempre o mesmo identificador, e assim as horas ficam.
pub fn added_id(exe: &Path) -> String {
    let path = win::simplify(exe).replace('/', "\\").to_lowercase();
    format!("added:{path}")
}

impl AddedGame {
    pub fn to_game(&self, covers: &Path) -> Game {
        let dir = self.exe.parent().map(Path::to_path_buf).unwrap_or_default();
        // A capa escolhida tambem serve de icone nas listas.
        let cover = self.cover.as_ref().map(|file| covers.join(file));
        Game {
            id: self.id.clone(),
            launcher: LauncherId::Added,
            name: self.name.clone(),
            install_dir: dir.clone(),
            size_bytes: None,
            last_played: None,
            launcher_minutes: None,
            launch: LaunchTarget::Exe {
                exe: self.exe.clone(),
                args: win::split_arguments(&self.args),
                dir,
            },
            art: Art {
                wide: cover.clone(),
                hero: cover.clone(),
                icon: cover,
                exe: Some(self.exe.clone()),
            },
        }
    }
}

/// Porque um caminho nao pode entrar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Empty,
    Missing,
    Folder,
    NotExe,
    /// Partilha de rede ou dispositivo: so discos locais.
    Network,
    /// Interpretes de comandos (cmd, powershell...).
    Blocked,
    /// O proprio Orbe.
    Itself,
    /// Um atalho que nao aponta para um programa.
    Shortcut,
}

/// O programa escolhido e, se veio de um atalho, os parametros dele.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub exe: PathBuf,
    pub args: String,
}

/// Um caminho colado: sem espacos nem aspas a volta.
pub fn clean_path(text: &str) -> String {
    let mut s = text.trim();
    while let Some(rest) = s.strip_prefix('"') {
        s = rest.strip_suffix('"').unwrap_or(rest).trim();
    }
    s.strip_suffix('"').unwrap_or(s).trim().to_string()
}

fn has_extension(path: &Path, want: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(want))
}

/// Confere o que se escreveu ou escolheu. `own` e o executavel do proprio Orbe.
pub fn inspect(text: &str, own: Option<&Path>) -> Result<Target, Refusal> {
    let text = clean_path(text);
    if text.is_empty() {
        return Err(Refusal::Empty);
    }
    if text.starts_with("\\\\") || text.starts_with("//") {
        return Err(Refusal::Network);
    }
    let mut exe = PathBuf::from(text.replace('/', "\\"));
    let mut args = String::new();
    if !is_local(&exe) || !exe.exists() {
        return Err(Refusal::Missing);
    }
    if exe.is_dir() {
        return Err(Refusal::Folder);
    }
    if has_extension(&exe, "lnk") {
        (exe, args) = resolve_shortcut(&exe).ok_or(Refusal::Shortcut)?;
        if !is_local(&exe) {
            return Err(Refusal::Network);
        }
        if !exe.is_file() {
            return Err(Refusal::Missing);
        }
        if !has_extension(&exe, "exe") {
            return Err(Refusal::Shortcut);
        }
    }
    if !has_extension(&exe, "exe") {
        return Err(Refusal::NotExe);
    }
    let name = exe
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if is_shell(&name) {
        return Err(Refusal::Blocked);
    }
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    let own = own.and_then(real);
    if (own.is_some() && own == real(&exe))
        || name == "orbe.exe"
            && version_string(&exe, "ProductName").is_some_and(|p| p.eq_ignore_ascii_case("Orbe"))
    {
        return Err(Refusal::Itself);
    }
    Ok(Target { exe, args })
}

/// O programa e os parametros de um atalho `.lnk`. Nao procura nem mostra janelas.
fn resolve_shortcut(path: &Path) -> Option<(PathBuf, String)> {
    let path = wide(&path.to_string_lossy());
    // Thread propria: o COM desta chamada nao interfere com o de quem chama.
    std::thread::scope(|scope| {
        scope
            .spawn(|| {
                // SAFETY: thread nova; o COM fecha-se depois de largar os objetos.
                unsafe {
                    let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
                    let result = read_shortcut(&path);
                    if started {
                        CoUninitialize();
                    }
                    result
                }
            })
            .join()
            .ok()
            .flatten()
    })
}

/// # Safety
/// O COM tem de estar iniciado nesta thread; `path` termina em zero.
unsafe fn read_shortcut(path: &[u16]) -> Option<(PathBuf, String)> {
    let text = |buffer: &[u16]| {
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..len])
    };
    // SAFETY: os buffers e a estrutura sao locais e do tamanho que as chamadas pedem.
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(PCWSTR(path.as_ptr()), STGM_READ).ok()?;
        let mut target = vec![0u16; 32_768];
        let mut data = WIN32_FIND_DATAW::default();
        link.GetPath(&mut target, &mut data, 0).ok()?;
        let mut args = vec![0u16; 32_768];
        link.GetArguments(&mut args).ok()?;
        let target = text(&target);
        (!target.is_empty()).then(|| (PathBuf::from(target), text(&args)))
    }
}

/// Um texto da informacao de versao do executavel ("ProductName"...).
fn version_string(exe: &Path, key: &str) -> Option<String> {
    let path = wide(&exe.to_string_lossy());
    // SAFETY: `data` tem o tamanho pedido pelo Windows e os ponteiros devolvidos por
    // `VerQueryValueW` apontam para dentro dele.
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None);
        if size == 0 || size > 1 << 22 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(path.as_ptr()), None, size, data.as_mut_ptr().cast()).ok()?;
        let query = |sub: &str| {
            let sub = wide(sub);
            let mut value = std::ptr::null_mut();
            let mut len = 0u32;
            VerQueryValueW(
                data.as_ptr().cast(),
                PCWSTR(sub.as_ptr()),
                &mut value,
                &mut len,
            )
            .as_bool()
            .then_some((value as *const u16, len as usize))
        };
        let (languages, bytes) = query("\\VarFileInfo\\Translation")?;
        if bytes < 4 {
            return None;
        }
        let pairs = std::slice::from_raw_parts(languages, bytes / 2);
        pairs.as_chunks::<2>().0.iter().find_map(|p| {
            let (value, len) = query(&format!(
                "\\StringFileInfo\\{:04x}{:04x}\\{key}",
                p[0], p[1]
            ))?;
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(value, len));
            let text = text.trim_end_matches('\0').trim();
            (!text.is_empty()).then(|| text.to_string())
        })
    }
}

/// Um nome de fabrica que nao diz o nome do jogo.
fn generic(name: &str) -> bool {
    const GENERIC: &[&str] = &[
        "bootstrappackagedgame",
        "unrealgame",
        "ue4game",
        "unity player",
        "unityplayer",
        "application",
        "setup",
        "game",
        "launcher",
        "electron",
        "nw.js",
        "java(tm) platform se binary",
        "openjdk platform binary",
    ];
    GENERIC.contains(&name.to_lowercase().as_str()) || name.chars().all(|c| !c.is_alphabetic())
}

/// O nome do ficheiro sem a extensao, os sufixos de compilacao e os separadores.
pub fn name_from_file(exe: &Path) -> String {
    let stem = exe
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut s = stem.replace(['_', '.'], " ");
    for suffix in ["-Win64-Shipping", "-WinGDK-Shipping", "-Win32-Shipping"] {
        if let Some(cut) = s.strip_suffix(suffix) {
            s = cut.to_string();
        }
    }
    let noise = |w: &&str| {
        !["x64", "x86", "win64", "win32", "dx11", "dx12"]
            .iter()
            .any(|n| w.eq_ignore_ascii_case(n))
    };
    let words: Vec<&str> = s.split([' ', '-']).filter(|w| !w.is_empty()).collect();
    let mut words: Vec<&str> = words.into_iter().filter(noise).collect();
    if words.is_empty() {
        words.push(&stem);
    }
    let lower = words.iter().all(|w| !w.chars().any(char::is_uppercase));
    // As ligacoes ficam em minuscula, menos a abrir o nome.
    let joins = ["de", "da", "das", "do", "dos", "e", "of", "the", "and"];
    words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let mut chars = w.chars();
            match chars.next() {
                Some(first) if lower && (i == 0 || !joins.contains(w)) => {
                    first.to_uppercase().chain(chars).collect()
                }
                _ => (*w).to_string(),
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

/// O nome proposto: o do produto, a descricao, ou o do ficheiro.
pub fn default_name(exe: &Path) -> String {
    ["ProductName", "FileDescription"]
        .into_iter()
        .filter_map(|key| version_string(exe, key))
        .find(|name| !generic(name))
        .unwrap_or_else(|| name_from_file(exe))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn shortcut(at: &Path, target: &Path, args: &str) {
        // SAFETY: COM nesta thread de teste; os textos terminam em zero.
        unsafe {
            let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            {
                let link: IShellLinkW =
                    CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
                let target = wide(&target.to_string_lossy());
                link.SetPath(PCWSTR(target.as_ptr())).unwrap();
                let args = wide(args);
                link.SetArguments(PCWSTR(args.as_ptr())).unwrap();
                let file: IPersistFile = link.cast().unwrap();
                let at = wide(&at.to_string_lossy());
                file.Save(PCWSTR(at.as_ptr()), true).unwrap();
            }
            if started {
                CoUninitialize();
            }
        }
    }

    fn file(dir: &TempDir, name: &str) -> PathBuf {
        dir.write(name, "x");
        dir.path().join(name)
    }

    #[test]
    fn quoted_and_non_ascii_paths_are_accepted() {
        let dir = TempDir::new("added");
        let exe = file(&dir, "Jogo de Ação ゲーム.exe");
        for text in [
            format!("{}", exe.display()),
            format!("\"{}\"", exe.display()),
            format!("  \"{}\"  ", exe.display()),
            exe.display().to_string().replace('\\', "/"),
        ] {
            assert_eq!(inspect(&text, None).unwrap().exe, exe, "{text}");
        }
    }

    #[test]
    fn what_is_refused_and_why() {
        let dir = TempDir::new("refused");
        let text = file(&dir, "leiame.txt");
        let shell = file(&dir, "cmd.exe");
        let own = file(&dir, "eu.exe");
        let at = |p: &Path| inspect(&p.to_string_lossy(), Some(&own));
        assert_eq!(inspect("  \"\" ", None), Err(Refusal::Empty));
        assert_eq!(at(&dir.path().join("nada.exe")), Err(Refusal::Missing));
        assert_eq!(inspect("jogo.exe", None), Err(Refusal::Missing));
        assert_eq!(at(dir.path()), Err(Refusal::Folder));
        assert_eq!(at(&text), Err(Refusal::NotExe));
        assert_eq!(at(&shell), Err(Refusal::Blocked));
        assert_eq!(at(&own), Err(Refusal::Itself));
        assert_eq!(inspect(r"\\pc\jogos\a.exe", None), Err(Refusal::Network));
    }

    #[test]
    fn a_shortcut_gives_its_program_and_arguments() {
        let dir = TempDir::new("lnk");
        let exe = file(&dir, "Jogo Ótimo.exe");
        let link = dir.path().join("Atalho é.lnk");
        shortcut(&link, &exe, "-windowed \"-name=Inês Silva\"");
        let got = inspect(&link.to_string_lossy(), None).unwrap();
        assert_eq!(added_id(&got.exe), added_id(&exe));
        assert_eq!(got.args, "-windowed \"-name=Inês Silva\"");

        let other = file(&dir, "notas.txt");
        let bad = dir.path().join("notas.lnk");
        shortcut(&bad, &other, "");
        assert_eq!(
            inspect(&bad.to_string_lossy(), None),
            Err(Refusal::Shortcut)
        );
        dir.write("lixo.lnk", "isto nao e um atalho");
        assert_eq!(
            inspect(&dir.path().join("lixo.lnk").to_string_lossy(), None),
            Err(Refusal::Shortcut)
        );
    }

    #[test]
    fn names_from_files_are_cleaned() {
        let name = |f: &str| name_from_file(Path::new(f));
        assert_eq!(name(r"c:\j\HogwartsLegacy.exe"), "HogwartsLegacy");
        assert_eq!(name(r"c:\j\Pal-Win64-Shipping.exe"), "Pal");
        assert_eq!(name(r"c:\j\dead_cells.exe"), "Dead Cells");
        assert_eq!(name(r"c:\j\shovel_knight_x64.exe"), "Shovel Knight");
        assert_eq!(name(r"c:\j\x64.exe"), "X64");
    }

    #[test]
    fn a_program_with_no_version_uses_its_file_name() {
        let dir = TempDir::new("name");
        let exe = file(&dir, "my_little_game.exe");
        assert_eq!(default_name(&exe), "My Little Game");
    }

    #[test]
    fn the_game_runs_from_its_folder_with_separate_arguments() {
        let added = AddedGame {
            id: added_id(Path::new(r"C:\Jogos\A B\jogo.exe")),
            name: "Jogo".into(),
            exe: r"C:\Jogos\A B\jogo.exe".into(),
            args: r#"-a "b c" -d="e f" """#.into(),
            cover: Some("capa.png".into()),
            added: 1,
        };
        assert_eq!(added.id, r"added:c:\jogos\a b\jogo.exe");
        let game = added.to_game(Path::new(r"C:\Dados\covers"));
        assert_eq!(game.launcher, LauncherId::Added);
        assert_eq!(
            game.launch,
            LaunchTarget::Exe {
                exe: added.exe.clone(),
                args: vec!["-a".into(), "b c".into(), "-d=e f".into(), "".into()],
                dir: r"C:\Jogos\A B".into(),
            }
        );
        assert_eq!(
            game.art.wide.as_deref(),
            Some(Path::new(r"C:\Dados\covers\capa.png"))
        );
    }
}

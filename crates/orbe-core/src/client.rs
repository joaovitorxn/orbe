//! O que os launchers com cliente proprio tem em comum: caminhos vindos de
//! dados alheios, o executavel do jogo, o tamanho e os avisos.
use crate::model::Problem;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

use crate::model::{Art, Game, LaunchTarget, LauncherId};
use crate::{track, win};

/// Tempo que cada launcher pode gastar a medir pastas; depois o tamanho fica
/// desconhecido.
const SIZE_BUDGET: Duration = Duration::from_millis(1500);

/// Uma pasta local e absoluta, que nao seja a raiz de um disco.
pub(crate) fn local_path(text: &str) -> Option<PathBuf> {
    let text = text.trim().trim_matches('"').trim().replace('/', "\\");
    let text = text.trim_end_matches('\\');
    let bytes = text.as_bytes();
    // `X:\algo`: sem caminhos de rede nem relativos.
    let local = bytes.len() > 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && bytes[2] == b'\\'
        && !text.contains(['\0', '"'])
        && !Path::new(text)
            .components()
            .any(|c| c == Component::ParentDir);
    local.then(|| PathBuf::from(text))
}

pub(crate) fn local_dir(text: &str) -> Option<PathBuf> {
    local_path(text).filter(|p| p.is_dir())
}

pub(crate) fn local_file(text: &str) -> Option<PathBuf> {
    local_path(text).filter(|p| p.is_file())
}

/// O ficheiro de um `DisplayIcon` (`"C:\x\y.exe",0`).
pub(crate) fn icon_file(value: &str) -> Option<PathBuf> {
    let value = value.trim();
    let file = match value.rsplit_once(',') {
        Some((file, index)) if index.trim().parse::<i32>().is_ok() => file,
        _ => value,
    };
    local_file(file)
}

/// `base` mais um caminho relativo que nao sai dela.
pub(crate) fn inside(base: &Path, relative: &str) -> Option<PathBuf> {
    let relative = relative.replace('/', "\\");
    let relative = relative.trim_matches('\\');
    let mut path = base.to_path_buf();
    for part in Path::new(relative).components() {
        match part {
            Component::Normal(part) => path.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some(path)
}

pub(crate) fn is_exe(path: &Path) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
}

pub(crate) fn exe_inside(base: &Path, relative: &str) -> Option<PathBuf> {
    inside(base, relative).filter(|p| is_exe(p) && p.is_file())
}

/// Sem os dados do launcher, o maior executavel que nao seja um auxiliar, ate
/// tres niveis abaixo. Serve so para a interface tirar um icone.
pub(crate) fn guess_exe(dir: &Path) -> Option<PathBuf> {
    let mut best: Option<(bool, u64, PathBuf)> = None;
    let mut pending = vec![(dir.to_path_buf(), 0)];
    let mut seen = 0usize;
    while let Some((folder, depth)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(folder) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > 4000 {
                return best.map(|(_, _, path)| path);
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if kind.is_dir() {
                if depth < 3 && !track::is_redist_folder(&name) {
                    pending.push((entry.path(), depth + 1));
                }
            } else if name.ends_with(".exe") && !track::is_helper(&name) {
                let size = entry.metadata().map_or(0, |m| m.len());
                let candidate = (!name.contains("launcher"), size, entry.path());
                if best.as_ref().is_none_or(|b| candidate > *b) {
                    best = Some(candidate);
                }
            }
        }
    }
    best.map(|(_, _, path)| path)
}

/// Mede pastas ate esgotar o tempo do launcher.
pub(crate) struct Sizer(Instant);

impl Sizer {
    pub fn new() -> Self {
        Self(Instant::now() + SIZE_BUDGET)
    }

    pub fn size(&self, dir: &Path) -> Option<u64> {
        win::dir_size_until(dir, Some(self.0)).filter(|&s| s > 0)
    }
}

/// Um nome vindo de um ficheiro alheio, numa linha so.
pub(crate) fn clean_name(name: &str) -> Option<String> {
    let name: String = name.chars().filter(|c| !c.is_control()).take(200).collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

pub(crate) fn folder_name(dir: &Path) -> Option<String> {
    clean_name(&dir.file_name()?.to_string_lossy())
}

/// Os campos que quase todos preenchem da mesma forma.
pub(crate) fn game(
    launcher: LauncherId,
    id: String,
    name: String,
    install_dir: PathBuf,
    launch: LaunchTarget,
    exe: Option<PathBuf>,
    sizer: &Sizer,
) -> Game {
    Game {
        id,
        launcher,
        name,
        size_bytes: sizer.size(&install_dir),
        install_dir,
        last_played: None,
        launcher_minutes: None,
        launch,
        art: Art {
            exe,
            ..Art::default()
        },
    }
}

/// Jogos que so o cliente abre, quando o cliente ja nao esta ca.
pub(crate) fn without_client(count: usize) -> Option<Problem> {
    (count > 0).then_some(Problem::NoClient { count })
}

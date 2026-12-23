//! Deteta quando o jogo esta a correr, olhando para os processos do sistema.
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE};
use windows::Win32::Storage::Packaging::Appx::GetPackageFamilyName;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime;
use windows::core::PWSTR;

use crate::model::{Game, LaunchTarget, LauncherId};
use crate::win;

const POLL: Duration = Duration::from_secs(2);
/// Tempo sem processos ate a sessao acabar (tolera lancadores intermedios).
const GRACE: Duration = Duration::from_secs(15);
const DETECT_TIMEOUT: Duration = Duration::from_secs(180);
const EARLY: Duration = Duration::from_secs(30);
const EARLY_POLL: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEvent {
    Started { at: i64 },
    Ended { started: i64, seconds: u64 },
    NotDetected,
}

#[derive(Debug, Clone, Default)]
struct ProcessInfo {
    pid: u32,
    parent: u32,
    path: String,
    /// Familia do pacote, nos apps do Windows.
    family: Option<String>,
}

trait ProcessSource {
    /// `None` se a lista nao pode ser obtida agora.
    fn processes(&mut self) -> Option<Vec<ProcessInfo>>;
}

trait Clock {
    /// Tempo monotono.
    fn now(&self) -> Duration;
    fn unix(&self) -> i64;
    fn sleep(&mut self, duration: Duration);
}

/// Decide se um processo pertence ao jogo.
#[derive(Debug)]
struct Matcher {
    /// Pastas em minusculas, terminadas em `\`.
    roots: Vec<String>,
    family: Option<String>,
    /// Executaveis de jogos protegidos, reconhecidos so pelo nome.
    names: &'static [&'static str],
    /// A pasta do jogo traz um `... Launcher.exe` que so abre o cliente.
    launcher_stubs: bool,
    /// O `.exe` exato de um jogo juntado a mao, em minusculas.
    programs: Vec<String>,
    /// Contam tambem os processos que o jogo abrir.
    descendants: bool,
}

/// Jogos com o Vanguard: nem se pede o caminho ao processo, basta a lista.
const PROTECTED: &[(&str, &[&str])] = &[
    (
        "riot:valorant.",
        &["valorant.exe", "valorant-win64-shipping.exe"],
    ),
    (
        "riot:league_of_legends.",
        &[
            "leagueclient.exe",
            "leagueclientux.exe",
            "leagueclientuxrender.exe",
            "league of legends.exe",
        ],
    ),
    ("riot:bacon.", &["lor.exe"]),
];

fn is_protected(file: &str) -> bool {
    PROTECTED
        .iter()
        .any(|(_, names)| names.iter().any(|n| n.eq_ignore_ascii_case(file)))
}

impl Matcher {
    fn new(dirs: &[String], family: Option<&str>) -> Self {
        let roots = dirs
            .iter()
            .map(|d| d.replace('/', "\\").to_lowercase())
            .map(|d| d.trim_end_matches('\\').to_string())
            // Nunca a raiz de um disco: apanharia tudo.
            .filter(|d| d.contains('\\'))
            .map(|d| d + "\\")
            .collect();
        Self {
            roots,
            family: family.map(str::to_lowercase),
            names: &[],
            launcher_stubs: false,
            programs: Vec::new(),
            descendants: false,
        }
    }

    fn for_game(game: &Game) -> Self {
        let added = game.launcher == LauncherId::Added;
        let mut dirs = Vec::new();
        // A pasta de um jogo juntado a mao pode ser uma de todos ("Transferencias"):
        // ai so o programa e o que ele abrir.
        if game.install_dir.is_absolute() && !(added && shared_folder(&game.install_dir)) {
            dirs.push(win::simplify(&game.install_dir));
            if let Ok(real) = std::fs::canonicalize(&game.install_dir) {
                dirs.push(win::simplify(&real));
            }
        }
        // Os pacotes correm muitas vezes a partir de `WindowsApps`, fora da
        // pasta do jogo, mas mantem a familia.
        let family = match &game.launch {
            LaunchTarget::Aumid(aumid) => aumid.split_once('!').map(|(family, _)| family),
            LaunchTarget::Uri(_) | LaunchTarget::Exe { .. } => None,
        };
        let mut matcher = Self::new(&dirs, family);
        matcher.names = PROTECTED
            .iter()
            .find(|(prefix, _)| game.id.starts_with(prefix))
            .map_or(&[], |(_, names)| names);
        matcher.launcher_stubs = game.launcher == LauncherId::BattleNet;
        if added && let LaunchTarget::Exe { exe, .. } = &game.launch {
            matcher.descendants = true;
            matcher.programs.push(win::simplify(exe).to_lowercase());
            if let Ok(real) = std::fs::canonicalize(exe) {
                matcher.programs.push(win::simplify(&real).to_lowercase());
            }
        }
        matcher
    }

    fn is_empty(&self) -> bool {
        self.roots.is_empty()
            && self.family.is_none()
            && self.names.is_empty()
            && self.programs.is_empty()
    }

    /// Os processos do jogo nesta lista. `before`: os que o eram na anterior.
    fn family_of(&self, list: &[ProcessInfo], before: &HashSet<u32>) -> HashSet<u32> {
        let mut found: HashSet<u32> = list
            .iter()
            .filter(|p| self.matches(p))
            .map(|p| p.pid)
            .collect();
        if !self.descendants {
            return found;
        }
        // Quem ja era continua a ser enquanto viver; os filhos juntam-se.
        found.extend(
            list.iter()
                .map(|p| p.pid)
                .filter(|pid| before.contains(pid)),
        );
        loop {
            let more: Vec<u32> = list
                .iter()
                .filter(|p| !found.contains(&p.pid) && p.parent != 0)
                .filter(|p| found.contains(&p.parent) || before.contains(&p.parent))
                .filter(|p| may_descend(&p.path.to_lowercase()))
                .map(|p| p.pid)
                .collect();
            if more.is_empty() {
                return found;
            }
            found.extend(more);
        }
    }

    fn matches(&self, process: &ProcessInfo) -> bool {
        let path = process.path.to_lowercase();
        // O programa escolhido conta sempre, tenha o nome que tiver.
        if self.programs.contains(&path) || self.names.contains(&path.as_str()) {
            return true;
        }
        let relative = self
            .roots
            .iter()
            .find_map(|r| path.strip_prefix(r.as_str()));
        let same_family = self.family.is_some()
            && process.family.as_ref().map(|f| f.to_lowercase()) == self.family;
        if relative.is_none() && !same_family {
            return false;
        }
        let file = path.rsplit('\\').next().unwrap_or_default();
        if self.launcher_stubs && (file.ends_with(" launcher.exe") || file == "agent.exe") {
            return false;
        }
        !is_helper(file) && !relative.is_some_and(in_redist_folder)
    }
}

/// Um filho que se deixa contar: nada do Windows, navegadores nem clientes, que
/// ficam abertos depois de o jogo fechar.
fn may_descend(path: &str) -> bool {
    const OTHERS: &[&str] = &[
        "explorer.exe",
        "msedge.exe",
        "chrome.exe",
        "firefox.exe",
        "opera.exe",
        "brave.exe",
        "steam.exe",
        "steamwebhelper.exe",
        "epicgameslauncher.exe",
        "discord.exe",
    ];
    let file = path.rsplit('\\').next().unwrap_or_default();
    !is_helper(file) && !OTHERS.contains(&file) && !path.contains(":\\windows\\")
}

/// Uma pasta onde convivem muitas coisas: nunca serve para reconhecer um jogo.
fn shared_folder(dir: &Path) -> bool {
    let key = |p: &Path| {
        win::simplify(p)
            .replace('/', "\\")
            .to_lowercase()
            .trim_end_matches('\\')
            .to_string()
    };
    let dir = key(dir);
    // A raiz de um disco.
    if !dir.contains('\\') {
        return true;
    }
    let mut parts = dir.rsplit('\\');
    let (last, parent) = (parts.next().unwrap_or_default(), parts.next());
    const NAMES: &[&str] = &[
        "desktop",
        "downloads",
        "documents",
        "games",
        "jogos",
        "users",
        "program files",
        "program files (x86)",
        "programdata",
        "windows",
        "temp",
    ];
    // Tambem a pasta de cada utilizador.
    if NAMES.contains(&last) || parent.is_some_and(|p| p == "users") {
        return true;
    }
    let env = |name: &str| std::env::var_os(name).map(|v| key(Path::new(&v)));
    if env("SystemRoot").is_some_and(|root| dir.strip_prefix(&root).is_some()) {
        return true;
    }
    let exact = [
        "LOCALAPPDATA",
        "APPDATA",
        "USERPROFILE",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "OneDrive",
        "TEMP",
        "PUBLIC",
    ];
    exact.iter().any(|name| env(name).as_ref() == Some(&dir))
        || env("LOCALAPPDATA").is_some_and(|l| dir == format!("{l}\\programs"))
}

/// Relatorios de erro, instaladores e servicos que nao sao o jogo.
pub(crate) fn is_helper(file: &str) -> bool {
    const PARTS: &[&str] = &[
        "crashhandler",
        "crashpad",
        "crashreport",
        "crashsender",
        "crash_reporter",
        "errorreporter",
        "bugreport",
        "vcredist",
        "vc_redist",
        "dxwebsetup",
        "dotnetfx",
        "oalinst",
        "physx",
        "uninstall",
        "unins0",
        // Anti-batota da EA e servicos da BattlEye.
        "eaanticheat.",
    ];
    const NAMES: &[&str] = &[
        "backgroundtaskhost.exe",
        // Clientes dos launchers e os seus auxiliares.
        "battle.net.exe",
        "blizzardbrowser.exe",
        "blizzarderror.exe",
        "eabackgroundservice.exe",
        "eaconnect_microsoft.exe",
        "eadesktop.exe",
        "ealauncher.exe",
        "ealocalhostsvc.exe",
        "galaxyclient.exe",
        "galaxyclient helper.exe",
        "galaxycommunication.exe",
        "origin.exe",
        "originwebhelperservice.exe",
        "riotclientservices.exe",
        "riotclientux.exe",
        "riotclientuxrender.exe",
        "ubisoftconnect.exe",
        "ubisoftextension.exe",
        "ubisoftgamelauncher.exe",
        "ubisoftgamelauncher64.exe",
        "upc.exe",
        "uplay.exe",
        "uplayservice.exe",
        "uplaywebcore.exe",
        "vgc.exe",
        "vgtray.exe",
        "beservice.exe",
        "beservice_x64.exe",
        "cleanup.exe",
        "createdump.exe",
        "crs-handler.exe",
        "crs-uploader.exe",
        "easyanticheat.exe",
        "easyanticheat_eos.exe",
        "gamelaunchhelper.exe",
        "runtimebroker.exe",
    ];
    NAMES.contains(&file) || file.ends_with("setup.exe") || PARTS.iter().any(|p| file.contains(p))
}

/// Pastas de redistribuiveis e instaladores, em minusculas.
pub(crate) fn is_redist_folder(folder: &str) -> bool {
    const FOLDERS: &[&str] = &[
        "_commonredist",
        "commonredist",
        "_redist",
        "redist",
        "redistributables",
        "__installer",
        "directx",
    ];
    FOLDERS.contains(&folder)
}

fn in_redist_folder(relative: &str) -> bool {
    let mut folders = relative.split('\\');
    folders.next_back();
    folders.any(is_redist_folder)
}

fn run(
    matcher: &Matcher,
    source: &mut impl ProcessSource,
    clock: &mut impl Clock,
    events: &Sender<SessionEvent>,
) {
    if matcher.is_empty() {
        let _ = events.send(SessionEvent::NotDetected);
        return;
    }
    let mut family = HashSet::new();
    let mut running = |source: &mut dyn ProcessSource| {
        source.processes().map(|list| {
            family = matcher.family_of(&list, &family);
            !family.is_empty()
        })
    };

    let began = clock.now();
    let (started, first_seen) = loop {
        if running(source) == Some(true) {
            break (clock.unix(), clock.now());
        }
        if clock.now().saturating_sub(began) >= DETECT_TIMEOUT {
            let _ = events.send(SessionEvent::NotDetected);
            return;
        }
        // Um programa que so abre outro dura pouco: no inicio olha-se mais vezes,
        // para lhe apanhar o filho.
        let early = matcher.descendants && clock.now().saturating_sub(began) < EARLY;
        clock.sleep(if early { EARLY_POLL } else { POLL });
    };
    if events.send(SessionEvent::Started { at: started }).is_err() {
        return;
    }

    let mut last_seen = first_seen;
    loop {
        clock.sleep(POLL);
        match running(source) {
            Some(true) => last_seen = clock.now(),
            Some(false) if clock.now().saturating_sub(last_seen) >= GRACE => break,
            _ => {}
        }
    }
    let _ = events.send(SessionEvent::Ended {
        started,
        seconds: last_seen.saturating_sub(first_seen).as_secs(),
    });
}

/// Processos reais. Guarda o caminho de cada PID para gastar quase nada.
#[derive(Default)]
struct SystemProcesses {
    known: HashMap<(u32, String), ProcessInfo>,
}

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: o handle e valido e fecha-se uma so vez.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Funciona mesmo com jogos empacotados ou elevados (acesso limitado).
fn query(pid: u32) -> Option<ProcessInfo> {
    // SAFETY: pede apenas consulta limitada; o handle e fechado por `Handle`.
    let process =
        Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?);
    let mut buffer = vec![0u16; 32_768];
    let mut len = buffer.len() as u32;
    // SAFETY: `len` indica a capacidade de `buffer`.
    unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut len,
        )
    }
    .ok()?;
    let path = String::from_utf16_lossy(&buffer[..len as usize]);

    let mut name = [0u16; 128];
    let mut name_len = name.len() as u32;
    // SAFETY: `name_len` indica a capacidade de `name`.
    let status =
        unsafe { GetPackageFamilyName(process.0, &mut name_len, Some(PWSTR(name.as_mut_ptr()))) };
    let family = (status == ERROR_SUCCESS && name_len > 0)
        .then(|| String::from_utf16_lossy(&name[..name_len as usize - 1]));
    Some(ProcessInfo {
        path,
        family,
        ..ProcessInfo::default()
    })
}

impl ProcessSource for SystemProcesses {
    fn processes(&mut self) -> Option<Vec<ProcessInfo>> {
        // SAFETY: fotografia da lista de processos, fechada por `Handle`.
        let snapshot = Handle(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }.ok()?);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        // SAFETY: `entry.dwSize` esta preenchido como a API exige.
        unsafe { Process32FirstW(snapshot.0, &mut entry) }.ok()?;
        let mut alive = HashMap::new();
        loop {
            let pid = entry.th32ProcessID;
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let key = (pid, String::from_utf16_lossy(&entry.szExeFile[..len]));
            let inspect = || {
                // Os jogos protegidos ficam so com o nome da lista.
                if is_protected(&key.1) {
                    let path = key.1.clone();
                    Some(ProcessInfo {
                        path,
                        ..ProcessInfo::default()
                    })
                } else {
                    query(pid)
                }
            };
            if pid > 4
                && let Some(info) = self.known.remove(&key).or_else(inspect)
            {
                let info = ProcessInfo {
                    pid,
                    parent: entry.th32ParentProcessID,
                    ..info
                };
                alive.insert(key, info);
            }
            // SAFETY: mesma fotografia e mesma estrutura.
            if unsafe { Process32NextW(snapshot.0, &mut entry) }.is_err() {
                break;
            }
        }
        self.known = alive;
        Some(self.known.values().cloned().collect())
    }
}

struct SystemClock;

impl Clock for SystemClock {
    /// Nao conta o tempo em que o computador esteve suspenso.
    fn now(&self) -> Duration {
        let mut ticks = 0u64;
        // SAFETY: `ticks` e um destino valido.
        let _ = unsafe { QueryUnbiasedInterruptTime(&mut ticks) };
        Duration::from_nanos(ticks.saturating_mul(100))
    }

    fn unix(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    }

    fn sleep(&mut self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

/// Acompanha a sessao do jogo noutra thread. Chame logo a seguir a `launch`.
pub fn track(game: &Game) -> Receiver<SessionEvent> {
    let (events, receiver) = std::sync::mpsc::channel();
    let game = game.clone();
    // Se a thread nao arrancar, o canal fecha e o recetor percebe.
    let _ = std::thread::Builder::new()
        .name("orbe-track".into())
        .spawn(move || {
            let matcher = Matcher::for_game(&game);
            run(
                &matcher,
                &mut SystemProcesses::default(),
                &mut SystemClock,
                &events,
            );
        });
    receiver
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: &str = r"C:\Jogos\Game\bin\game.exe";

    /// Relogio e processos simulados: `alive(t)` diz o que corre no segundo `t`.
    struct Fake<F> {
        time: std::rc::Rc<std::cell::Cell<u64>>,
        alive: F,
    }

    impl<F: Fn(u64) -> Option<Vec<&'static str>>> ProcessSource for Fake<F> {
        fn processes(&mut self) -> Option<Vec<ProcessInfo>> {
            (self.alive)(self.time.get()).map(|list| {
                list.into_iter()
                    .enumerate()
                    .map(|(i, path)| ProcessInfo {
                        pid: 100 + i as u32,
                        path: path.into(),
                        ..ProcessInfo::default()
                    })
                    .collect()
            })
        }
    }

    struct FakeClock(std::rc::Rc<std::cell::Cell<u64>>);

    impl Clock for FakeClock {
        fn now(&self) -> Duration {
            Duration::from_secs(self.0.get())
        }
        fn unix(&self) -> i64 {
            1_000 + self.0.get() as i64
        }
        fn sleep(&mut self, duration: Duration) {
            self.0.set(self.0.get() + duration.as_secs());
            assert!(self.0.get() < 10_000, "o ciclo nao terminou");
        }
    }

    fn simulate(alive: impl Fn(u64) -> Option<Vec<&'static str>>) -> (Vec<SessionEvent>, u64) {
        let time = std::rc::Rc::new(std::cell::Cell::new(0));
        let matcher = Matcher::new(&[r"C:\Jogos\Game".into()], None);
        let (events, receiver) = std::sync::mpsc::channel();
        let mut source = Fake {
            time: time.clone(),
            alive,
        };
        run(&matcher, &mut source, &mut FakeClock(time.clone()), &events);
        (receiver.try_iter().collect(), time.get())
    }

    fn when(running: bool) -> Option<Vec<&'static str>> {
        Some(if running { vec![GAME] } else { Vec::new() })
    }

    #[test]
    fn a_normal_session() {
        let (events, _) = simulate(|t| when((10..=70).contains(&t)));
        assert_eq!(
            events,
            [
                SessionEvent::Started { at: 1_010 },
                SessionEvent::Ended {
                    started: 1_010,
                    seconds: 60
                }
            ]
        );
    }

    #[test]
    fn a_launcher_stub_does_not_split_the_session() {
        // O intermediario sai aos 6 s e o jogo aparece 12 s depois.
        let (events, _) = simulate(|t| when(t <= 6 || (18..=40).contains(&t)));
        assert_eq!(events.len(), 2);
        assert_eq!(
            events[1],
            SessionEvent::Ended {
                started: 1_000,
                seconds: 40
            }
        );
    }

    #[test]
    fn gives_up_after_three_minutes() {
        let (events, at) = simulate(|_| when(false));
        assert_eq!(events, [SessionEvent::NotDetected]);
        assert_eq!(at, 180);
    }

    #[test]
    fn a_failed_snapshot_does_not_end_the_session() {
        let (events, _) = simulate(|t| {
            if (10..100).contains(&t) {
                None
            } else {
                when(t <= 120)
            }
        });
        assert_eq!(
            events[1],
            SessionEvent::Ended {
                started: 1_000,
                seconds: 120
            }
        );
    }

    #[test]
    fn matching_respects_folder_boundaries_and_helpers() {
        let matcher = Matcher::new(&[r"C:\Jogos\Game".into()], None);
        let matches = |path: &str| {
            matcher.matches(&ProcessInfo {
                path: path.into(),
                family: None,
                ..ProcessInfo::default()
            })
        };
        assert!(matches(r"c:\JOGOS\game\Bin\Game.exe"));
        assert!(!matches(r"C:\Jogos\Game 2\game.exe"));
        assert!(!matches(r"C:\Jogos\Game\UnityCrashHandler64.exe"));
        assert!(!matches(r"C:\Jogos\Game\_CommonRedist\DirectX\x.exe"));
        assert!(!matches(
            r"C:\Jogos\Game\EasyAntiCheat\EasyAntiCheat_EOS_Setup.exe"
        ));
        assert!(Matcher::new(&[r"C:\".into()], None).is_empty());
    }

    #[test]
    fn packaged_games_match_by_family() {
        let matcher = Matcher::new(&[r"E:\XboxGames\Jogo\Content".into()], Some("A.Jogo_x1"));
        let process = |path: &str, family: &str| ProcessInfo {
            path: path.into(),
            family: Some(family.into()),
            ..ProcessInfo::default()
        };
        assert!(matcher.matches(&process(
            r"C:\Program Files\WindowsApps\A\jogo.exe",
            "a.jogo_x1"
        )));
        assert!(!matcher.matches(&process(r"C:\Program Files\WindowsApps\B\jogo.exe", "b_x1")));
        assert!(!matcher.matches(&process(r"C:\x\GameLaunchHelper.exe", "A.Jogo_x1")));
    }

    fn tracked(launcher: LauncherId, id: &str, launch: LaunchTarget) -> Matcher {
        Matcher::for_game(&Game {
            id: id.into(),
            launcher,
            name: String::new(),
            install_dir: r"C:\Jogos\Jogo".into(),
            size_bytes: None,
            last_played: None,
            launcher_minutes: None,
            launch,
            art: Default::default(),
        })
    }

    #[test]
    fn launcher_clients_and_stubs_are_not_the_game() {
        let uri = || LaunchTarget::Uri(String::new());
        let at = |path: &str| ProcessInfo {
            path: path.into(),
            family: None,
            ..ProcessInfo::default()
        };
        let matcher = tracked(LauncherId::BattleNet, "battlenet:wow", uri());
        assert!(matcher.matches(&at(r"C:\Jogos\Jogo\_retail_\Wow.exe")));
        for file in [
            "World of Warcraft Launcher.exe",
            "BlizzardError.exe",
            "Battle.net.exe",
            "Agent.exe",
        ] {
            assert!(
                !matcher.matches(&at(&format!(r"C:\Jogos\Jogo\{file}"))),
                "{file}"
            );
        }
        let matcher = tracked(LauncherId::Steam, "steam:1", uri());
        assert!(matcher.matches(&at(r"C:\Jogos\Jogo\Game Launcher.exe")));
        for file in [
            "EADesktop.exe",
            "upc.exe",
            "GalaxyClient.exe",
            "RiotClientServices.exe",
            "vgc.exe",
            "EAAntiCheat.GameServiceLauncher.exe",
        ] {
            assert!(
                !matcher.matches(&at(&format!(r"C:\Jogos\Jogo\{file}"))),
                "{file}"
            );
        }
    }

    #[test]
    fn protected_games_match_by_name_only() {
        let uri = LaunchTarget::Uri(String::new());
        let matcher = tracked(LauncherId::Riot, "riot:valorant.live", uri);
        let name = |path: &str| ProcessInfo {
            path: path.into(),
            family: None,
            ..ProcessInfo::default()
        };
        assert!(matcher.matches(&name("VALORANT-Win64-Shipping.exe")));
        assert!(!matcher.matches(&name("LeagueClient.exe")));
        assert!(is_protected("League of Legends.exe") && !is_protected("game.exe"));
    }

    #[test]
    fn the_real_process_list_contains_this_test() {
        let me = win::simplify(&std::env::current_exe().unwrap()).to_lowercase();
        let mut source = SystemProcesses::default();
        for _ in 0..2 {
            let list = source.processes().unwrap();
            assert!(list.iter().any(|p| p.path.to_lowercase() == me));
        }
    }

    fn added(dir: &str, file: &str) -> Matcher {
        let exe: std::path::PathBuf = format!(r"{dir}\{file}").into();
        Matcher::for_game(&Game {
            id: "added:x".into(),
            launcher: LauncherId::Added,
            name: String::new(),
            install_dir: dir.into(),
            size_bytes: None,
            last_played: None,
            launcher_minutes: None,
            launch: LaunchTarget::Exe {
                exe,
                args: Vec::new(),
                dir: dir.into(),
            },
            art: Default::default(),
        })
    }

    fn process(pid: u32, parent: u32, path: &str) -> ProcessInfo {
        ProcessInfo {
            pid,
            parent,
            path: path.into(),
            family: None,
        }
    }

    #[test]
    fn an_added_game_in_a_shared_folder_is_only_its_own_program() {
        let profile = std::env::var("USERPROFILE").unwrap();
        let windows = std::env::var("SystemRoot").unwrap();
        for dir in [
            format!(r"{profile}\Desktop"),
            format!(r"{profile}\Downloads"),
            profile,
            std::env::var("ProgramFiles").unwrap(),
            std::env::var("LOCALAPPDATA").unwrap(),
            format!(r"{windows}\System32"),
            r"D:\Games".into(),
            r"E:\".into(),
        ] {
            assert!(shared_folder(Path::new(&dir)), "{dir}");
            let m = added(dir.trim_end_matches('\\'), "setup.exe");
            let own = format!(r"{}\SETUP.exe", dir.trim_end_matches('\\'));
            let other = format!(r"{}\outro.exe", dir.trim_end_matches('\\'));
            assert!(m.matches(&process(1, 0, &own)), "{own}");
            assert!(!m.matches(&process(2, 0, &other)), "{other}");
        }
        let m = added(r"D:\Games\Celeste", "Celeste.exe");
        assert!(!shared_folder(Path::new(r"D:\Games\Celeste")));
        assert!(m.matches(&process(3, 0, r"D:\Games\Celeste\bin\core.exe")));
        assert!(!m.matches(&process(4, 0, r"D:\Games\Celeste 2\core.exe")));
    }

    #[test]
    fn what_an_added_game_opens_counts_even_after_it_leaves() {
        let m = added(r"C:\Users\ana\Downloads", "abre.exe");
        let stub = process(10, 1, r"C:\Users\ana\Downloads\abre.exe");
        let child = process(11, 10, r"D:\outro\jogo.exe");
        let grandchild = process(12, 11, r"D:\outro\motor.exe");
        let browser = process(
            13,
            11,
            r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        );
        let system = process(14, 10, r"C:\Windows\System32\conhost.exe");
        let stranger = process(20, 1, r"D:\outro\jogo.exe");

        let none = HashSet::new();
        let first = m.family_of(&[stub, child.clone(), system, stranger.clone()], &none);
        assert_eq!(first, HashSet::from([10, 11]));
        // O primeiro fecha-se; o filho fica e tem um neto.
        let second = m.family_of(
            &[child, grandchild.clone(), browser.clone(), stranger.clone()],
            &first,
        );
        assert_eq!(second, HashSet::from([11, 12]));
        // So o navegador aberto pelo jogo ja nao conta.
        let third = m.family_of(&[browser, stranger], &second);
        assert!(third.is_empty(), "{third:?}");

        // Os outros jogos continuam a olhar so para as pastas.
        let plain = Matcher::new(&[r"C:\Jogos\Game".into()], None);
        let list = [
            process(1, 0, r"C:\Jogos\Game\a.exe"),
            process(2, 1, r"D:\outro\b.exe"),
        ];
        assert_eq!(plain.family_of(&list, &none), HashSet::from([1]));
    }

    /// Com um programa de ensaio verdadeiro: ORBE_HELPER=caminho.exe e
    /// `cargo test -- --ignored`. Abre-o, segue o filho dele e mede a sessao.
    #[test]
    #[ignore = "precisa de ORBE_HELPER"]
    fn a_real_helper_is_launched_and_followed() {
        let exe = std::path::PathBuf::from(std::env::var("ORBE_HELPER").expect("ORBE_HELPER"));
        let out = exe.with_extension("log");
        let _ = std::fs::remove_file(&out);
        let game = crate::AddedGame {
            id: crate::added_id(&exe),
            name: "Ensaio".into(),
            exe: exe.clone(),
            args: r#"spawn "um dois" ação"#.into(),
            cover: None,
            added: 0,
        }
        .to_game(Path::new("."));
        let events = track(&game);
        crate::launch(&game).unwrap();
        let wait = Duration::from_secs(60);
        assert!(matches!(
            events.recv_timeout(wait),
            Ok(SessionEvent::Started { .. })
        ));
        let Ok(SessionEvent::Ended { seconds, .. }) = events.recv_timeout(wait) else {
            panic!("a sessao nao acabou");
        };
        // O pai sai logo; o filho dura seis segundos.
        assert!((4..=9).contains(&seconds), "{seconds}");
        let log = std::fs::read_to_string(&out).unwrap();
        assert!(log.contains("spawn|um dois|ação"), "{log}");
        let dir = exe
            .parent()
            .unwrap()
            .display()
            .to_string()
            .replace('/', r"\")
            .to_lowercase();
        assert!(log.to_lowercase().contains(&dir), "{log}");
    }
}

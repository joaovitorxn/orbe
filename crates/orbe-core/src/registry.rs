//! Leitura do registo atras de uma interface, para os testes usarem um falso.
use crate::win::{self, Hive};

pub(crate) trait Registry {
    fn string(&self, hive: Hive, key: &str, value: &str) -> Option<String>;
    fn subkeys(&self, hive: Hive, key: &str) -> Vec<String>;
}

pub(crate) struct SystemRegistry;

impl Registry for SystemRegistry {
    fn string(&self, hive: Hive, key: &str, value: &str) -> Option<String> {
        win::registry_string(hive, key, value)
    }

    fn subkeys(&self, hive: Hive, key: &str) -> Vec<String> {
        win::registry_subkeys(hive, key)
    }
}

const UNINSTALL: [(Hive, &str); 3] = [
    (
        Hive::LocalMachine,
        r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall",
    ),
    (
        Hive::LocalMachine,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
    ),
    (
        Hive::CurrentUser,
        r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
    ),
];

/// Uma entrada de "Adicionar ou remover programas".
#[derive(Debug, Default, Clone)]
pub(crate) struct Uninstall {
    pub key: String,
    pub name: String,
    pub location: String,
    pub icon: String,
    pub command: String,
}

/// So le as entradas cujo nome de chave ou editor passa no filtro.
pub(crate) fn uninstall_entries(
    registry: &dyn Registry,
    wanted: impl Fn(&str, &str) -> bool,
) -> Vec<Uninstall> {
    let mut found = Vec::new();
    for (hive, root) in UNINSTALL {
        for key in registry.subkeys(hive, root) {
            let path = format!(r"{root}\{key}");
            let value = |name: &str| registry.string(hive, &path, name).unwrap_or_default();
            let publisher = value("Publisher");
            if !wanted(&key, &publisher) {
                continue;
            }
            found.push(Uninstall {
                name: value("DisplayName"),
                location: value("InstallLocation"),
                icon: value("DisplayIcon"),
                command: value("UninstallString"),
                key,
            });
        }
    }
    found
}

/// O programa registado para um protocolo (`origin2://`, `battlenet://`...).
pub(crate) fn protocol_program(registry: &dyn Registry, scheme: &str) -> Option<String> {
    let tail = format!(r"{scheme}\shell\open\command");
    [
        (Hive::CurrentUser, format!(r"Software\Classes\{tail}")),
        (Hive::LocalMachine, format!(r"SOFTWARE\Classes\{tail}")),
    ]
    .into_iter()
    .find_map(|(hive, key)| registry.string(hive, &key, ""))
    .map(|command| match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or_default().to_string(),
        None => command.split(" \"").next().unwrap_or_default().to_string(),
    })
}

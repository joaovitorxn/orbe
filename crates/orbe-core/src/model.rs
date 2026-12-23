//! Tipos partilhados entre o nucleo e a interface.
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LauncherId {
    Steam,
    Epic,
    Xbox,
    Gog,
    Ea,
    Ubisoft,
    BattleNet,
    Riot,
    /// Juntado a mao pelo utilizador: nao e um launcher e nunca se procura.
    Added,
}

impl LauncherId {
    /// Os oito launchers que se procuram.
    pub const ALL: [LauncherId; 8] = [
        Self::Steam,
        Self::Epic,
        Self::Xbox,
        Self::Gog,
        Self::Ea,
        Self::Ubisoft,
        Self::BattleNet,
        Self::Riot,
    ];

    /// Os launchers e os "Adicionados": tudo de onde um jogo pode vir.
    pub const EVERY: [LauncherId; 9] = [
        Self::Steam,
        Self::Epic,
        Self::Xbox,
        Self::Gog,
        Self::Ea,
        Self::Ubisoft,
        Self::BattleNet,
        Self::Riot,
        Self::Added,
    ];

    /// Identificador estavel, o mesmo que comeca o `id` dos jogos.
    pub fn key(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Epic => "epic",
            Self::Xbox => "xbox",
            Self::Gog => "gog",
            Self::Ea => "ea",
            Self::Ubisoft => "ubisoft",
            Self::BattleNet => "battlenet",
            Self::Riot => "riot",
            Self::Added => "added",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Epic => "Epic Games",
            Self::Xbox => "Xbox",
            Self::Gog => "GOG",
            Self::Ea => "EA App",
            Self::Ubisoft => "Ubisoft Connect",
            Self::BattleNet => "Battle.net",
            Self::Riot => "Riot Games",
            Self::Added => "Adicionados",
        }
    }

    /// "a Steam", "o Xbox": so estes sao femininos.
    fn feminine(self) -> bool {
        matches!(self, Self::Steam | Self::Epic | Self::Gog | Self::Riot)
    }

    /// O nome com o artigo que a frase pede: a unica fonte de concordancia.
    pub fn phrase(self, form: Phrase) -> String {
        let name = self.name();
        let f = self.feminine();
        match form {
            Phrase::The => format!("{} {name}", if f { "a" } else { "o" }),
            Phrase::Of => format!("{} {name}", if f { "da" } else { "do" }),
            Phrase::By => format!("{} {name}", if f { "pela" } else { "pelo" }),
            Phrase::Missing => {
                format!("{name} não {}", if f { "encontrada" } else { "encontrado" })
            }
        }
    }
}

/// Em que frase entra o nome de um launcher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phrase {
    /// "a Steam", "o Battle.net".
    The,
    /// "da Steam", "do Battle.net".
    Of,
    /// "pela Steam", "pelo Battle.net".
    By,
    /// "Steam não encontrada", "Battle.net não encontrado".
    Missing,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_articles_of_all_eight() {
        use Phrase::{By, Missing, Of, The};
        let want = [
            (
                "Steam",
                "a Steam",
                "da Steam",
                "pela Steam",
                "Steam não encontrada",
            ),
            (
                "Epic Games",
                "a Epic Games",
                "da Epic Games",
                "pela Epic Games",
                "Epic Games não encontrada",
            ),
            (
                "Xbox",
                "o Xbox",
                "do Xbox",
                "pelo Xbox",
                "Xbox não encontrado",
            ),
            ("GOG", "a GOG", "da GOG", "pela GOG", "GOG não encontrada"),
            (
                "EA App",
                "o EA App",
                "do EA App",
                "pelo EA App",
                "EA App não encontrado",
            ),
            (
                "Ubisoft Connect",
                "o Ubisoft Connect",
                "do Ubisoft Connect",
                "pelo Ubisoft Connect",
                "Ubisoft Connect não encontrado",
            ),
            (
                "Battle.net",
                "o Battle.net",
                "do Battle.net",
                "pelo Battle.net",
                "Battle.net não encontrado",
            ),
            (
                "Riot Games",
                "a Riot Games",
                "da Riot Games",
                "pela Riot Games",
                "Riot Games não encontrada",
            ),
        ];
        for (id, w) in LauncherId::ALL.into_iter().zip(want) {
            assert_eq!(id.name(), w.0);
            assert_eq!(
                [
                    id.phrase(The),
                    id.phrase(Of),
                    id.phrase(By),
                    id.phrase(Missing)
                ],
                [w.1, w.2, w.3, w.4]
            );
        }
    }
}

/// Como abrir o jogo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LaunchTarget {
    /// Endereco de protocolo, como `steam://rungameid/570`.
    Uri(String),
    /// App empacotado do Windows (`Familia!App`).
    Aumid(String),
    /// Programa do launcher (ou do proprio jogo), sem linha de comandos:
    /// cada argumento vai separado.
    Exe {
        exe: PathBuf,
        args: Vec<String>,
        dir: PathBuf,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Art {
    /// Imagem larga (header, ~460x215).
    pub wide: Option<PathBuf>,
    /// Fundo grande (hero).
    pub hero: Option<PathBuf>,
    pub icon: Option<PathBuf>,
    /// Executavel do jogo, para a interface tirar um icone quando nao ha arte.
    pub exe: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Game {
    /// Estavel entre leituras, como `steam:570`.
    pub id: String,
    pub launcher: LauncherId,
    pub name: String,
    pub install_dir: PathBuf,
    pub size_bytes: Option<u64>,
    /// Segundos desde 1970, segundo o launcher.
    pub last_played: Option<i64>,
    /// Minutos contados pelo launcher.
    pub launcher_minutes: Option<u32>,
    pub launch: LaunchTarget,
    pub art: Art,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "StoredInfo")]
pub struct LauncherInfo {
    pub id: LauncherId,
    pub installed: bool,
    /// O que impediu parte da leitura. A interface diz cada um no seu idioma.
    pub problems: Vec<Problem>,
}

/// Uma falha de leitura, sem texto: o nucleo nao sabe o idioma.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Problem {
    /// A leitura do launcher rebentou.
    ScanFailed,
    /// Jogos que so o cliente abre, e o cliente ja nao esta ca.
    NoClient {
        count: usize,
    },
    BattleNetList,
    EaData {
        count: usize,
    },
    EpicRead {
        error: String,
    },
    EpicManifests {
        count: usize,
    },
    GogFiles {
        count: usize,
    },
    RiotData {
        count: usize,
    },
    SteamLibrary {
        path: String,
    },
    SteamLibraryList,
    SteamManifests {
        count: usize,
    },
    XboxPackages {
        error: String,
    },
    /// Frase ja escrita, guardada por uma versao anterior (em portugues).
    Legacy(String),
}

/// O que ha na base de dados: as versoes antigas guardavam uma frase em `problem`.
#[derive(Deserialize)]
struct StoredInfo {
    id: LauncherId,
    installed: bool,
    #[serde(default)]
    problem: Option<String>,
    #[serde(default)]
    problems: Vec<Problem>,
}

impl From<StoredInfo> for LauncherInfo {
    fn from(s: StoredInfo) -> Self {
        let mut problems = s.problems;
        problems.extend(s.problem.map(Problem::Legacy));
        LauncherInfo {
            id: s.id,
            installed: s.installed,
            problems,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Library {
    pub games: Vec<Game>,
    pub launchers: Vec<LauncherInfo>,
}

#[cfg(test)]
mod problem_tests {
    use super::*;

    #[test]
    fn an_old_stored_warning_still_loads() {
        let old = r#"{"id":"Steam","installed":true,"problem":"falhou"}"#;
        let info: LauncherInfo = serde_json::from_str(old).unwrap();
        assert_eq!(info.problems, [Problem::Legacy("falhou".into())]);
        let none = r#"{"id":"Epic","installed":false,"problem":null}"#;
        let info: LauncherInfo = serde_json::from_str(none).unwrap();
        assert!(info.problems.is_empty());
        let new = LauncherInfo {
            id: LauncherId::Ea,
            installed: true,
            problems: vec![Problem::NoClient { count: 2 }],
        };
        let text = serde_json::to_string(&new).unwrap();
        assert_eq!(serde_json::from_str::<LauncherInfo>(&text).unwrap(), new);
    }
}

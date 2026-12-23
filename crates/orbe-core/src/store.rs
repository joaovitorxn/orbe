//! Dados proprios do Orbe: favoritos, ocultos, sessoes e definicoes.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};

use crate::added::AddedGame;
use crate::model::Library;

/// Cada entrada leva a base de dados a versao seguinte. So se acrescenta.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE games (
        id       TEXT PRIMARY KEY,
        favorite INTEGER NOT NULL DEFAULT 0,
        hidden   INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE sessions (
        id      INTEGER PRIMARY KEY,
        game_id TEXT    NOT NULL,
        started INTEGER NOT NULL,
        seconds INTEGER NOT NULL,
        UNIQUE (game_id, started)
    );
    CREATE TABLE settings (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
",
    "
    CREATE TABLE cache (
        key   TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
",
    "
    CREATE TABLE added (
        id    TEXT PRIMARY KEY,
        name  TEXT NOT NULL,
        exe   TEXT NOT NULL,
        args  TEXT NOT NULL,
        cover TEXT,
        added INTEGER NOT NULL
    );
    CREATE TABLE names (
        id   TEXT PRIMARY KEY,
        name TEXT NOT NULL
    );
",
];

pub(crate) const DIR: &str = "Orbe";
pub(crate) const DB_FILE: &str = "orbe.db";
pub(crate) const SCHEMA: i64 = MIGRATIONS.len() as i64;

/// `?1` nulo pede todos os jogos.
const STATS: &str = "
    SELECT ids.id,
           COALESCE(g.favorite, 0),
           COALESCE(g.hidden, 0),
           COALESCE(s.seconds, 0),
           COALESCE(s.sessions, 0),
           s.last_played
    FROM (SELECT id FROM games UNION SELECT game_id FROM sessions) AS ids
    LEFT JOIN games AS g ON g.id = ids.id
    LEFT JOIN (
        SELECT game_id,
               SUM(seconds) AS seconds,
               COUNT(*) AS sessions,
               MAX(started + seconds) AS last_played
        FROM sessions
        GROUP BY game_id
    ) AS s ON s.game_id = ids.id
    WHERE ?1 IS NULL OR ids.id = ?1";

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Stats {
    pub favorite: bool,
    pub hidden: bool,
    pub seconds: u64,
    pub sessions: u32,
    /// Fim da sessao mais recente, em segundos desde 1970.
    pub last_played: Option<i64>,
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("erro ao aceder à pasta de dados: {0}")]
    Io(#[from] std::io::Error),
    #[error("erro na base de dados: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("a base de dados foi criada por uma versão mais nova (esquema {0})")]
    NewerSchema(i64),
    #[error("a cópia da base de dados não passou a verificação")]
    Unusable,
}

pub struct Store {
    connection: Mutex<Connection>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Store, StoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut connection = Connection::open(path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "NORMAL")?;
        migrate(&mut connection)?;
        Ok(Store {
            connection: Mutex::new(connection),
        })
    }

    /// `%LOCALAPPDATA%`.
    pub fn data_base() -> Option<PathBuf> {
        std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    }

    pub fn default_path() -> Option<PathBuf> {
        Store::data_base().map(|base| base.join(DIR).join(DB_FILE))
    }

    fn connection(&self) -> MutexGuard<'_, Connection> {
        self.connection
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub fn stats(&self, game_id: &str) -> Result<Stats, StoreError> {
        Ok(self
            .query_stats(Some(game_id))?
            .remove(game_id)
            .unwrap_or_default())
    }

    pub fn all_stats(&self) -> Result<HashMap<String, Stats>, StoreError> {
        self.query_stats(None)
    }

    fn query_stats(&self, game_id: Option<&str>) -> Result<HashMap<String, Stats>, StoreError> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached(STATS)?;
        let rows = statement.query_map(params![game_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                Stats {
                    favorite: row.get(1)?,
                    hidden: row.get(2)?,
                    seconds: row.get::<_, i64>(3)?.max(0) as u64,
                    sessions: row.get(4)?,
                    last_played: row.get(5)?,
                },
            ))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn set_favorite(&self, id: &str, value: bool) -> Result<(), StoreError> {
        self.connection().execute(
            "INSERT INTO games (id, favorite) VALUES (?1, ?2)
             ON CONFLICT (id) DO UPDATE SET favorite = excluded.favorite",
            params![id, value],
        )?;
        Ok(())
    }

    pub fn set_hidden(&self, id: &str, value: bool) -> Result<(), StoreError> {
        self.connection().execute(
            "INSERT INTO games (id, hidden) VALUES (?1, ?2)
             ON CONFLICT (id) DO UPDATE SET hidden = excluded.hidden",
            params![id, value],
        )?;
        Ok(())
    }

    /// Repetir a mesma sessao nao a conta duas vezes.
    pub fn record_session(
        &self,
        id: &str,
        started_unix: i64,
        seconds: u64,
    ) -> Result<(), StoreError> {
        let seconds = i64::try_from(seconds).unwrap_or(i64::MAX);
        self.connection().execute(
            "INSERT INTO sessions (game_id, started, seconds) VALUES (?1, ?2, ?3)
             ON CONFLICT (game_id, started)
             DO UPDATE SET seconds = MAX(seconds, excluded.seconds)",
            params![id, started_unix, seconds],
        )?;
        Ok(())
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        Ok(self
            .connection()
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Ha alguma definicao gravada?
    pub fn has_settings(&self) -> Result<bool, StoreError> {
        Ok(self
            .connection()
            .query_row("SELECT EXISTS (SELECT 1 FROM settings)", [], |row| {
                row.get(0)
            })?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        self.connection().execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Como se uma versao mais nova tivesse mudado o esquema (testes da atualizacao).
    #[cfg(any(test, debug_assertions, feature = "update-test"))]
    pub fn pretend_newer_schema(&self) -> Result<(), StoreError> {
        self.connection()
            .pragma_update(None, "user_version", SCHEMA + 1)?;
        Ok(())
    }

    /// Os jogos juntados a mao, pela ordem em que entraram.
    pub fn added_games(&self) -> Result<Vec<AddedGame>, StoreError> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached(
            "SELECT id, name, exe, args, cover, added FROM added ORDER BY added, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(AddedGame {
                id: row.get(0)?,
                name: row.get(1)?,
                exe: PathBuf::from(row.get::<_, String>(2)?),
                args: row.get(3)?,
                cover: row.get(4)?,
                added: row.get(5)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Junta ou altera um jogo. Nada mais se mexe: as horas ficam no identificador.
    pub fn put_added(&self, game: &AddedGame) -> Result<(), StoreError> {
        self.connection().execute(
            "INSERT OR REPLACE INTO added (id, name, exe, args, cover, added)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                game.id,
                game.name,
                game.exe.to_string_lossy(),
                game.args,
                game.cover,
                game.added
            ],
        )?;
        Ok(())
    }

    /// Tira o jogo do Orbe; as sessoes continuam guardadas.
    pub fn remove_added(&self, id: &str) -> Result<(), StoreError> {
        self.connection()
            .execute("DELETE FROM added WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Os nomes que o utilizador mudou, por jogo.
    pub fn names(&self) -> Result<HashMap<String, String>, StoreError> {
        let connection = self.connection();
        let mut statement = connection.prepare_cached("SELECT id, name FROM names")?;
        let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// `None` volta ao nome original.
    pub fn set_name(&self, id: &str, name: Option<&str>) -> Result<(), StoreError> {
        match name {
            Some(name) => self.connection().execute(
                "INSERT INTO names (id, name) VALUES (?1, ?2)
                 ON CONFLICT (id) DO UPDATE SET name = excluded.name",
                params![id, name],
            )?,
            None => self
                .connection()
                .execute("DELETE FROM names WHERE id = ?1", params![id])?,
        };
        Ok(())
    }

    /// Guarda o resultado da ultima procura de jogos.
    pub fn save_scan(&self, library: &Library) -> Result<(), StoreError> {
        // Um caminho que nao seja texto nao se guarda: fica sem cache.
        let Ok(json) = serde_json::to_string(library) else {
            return Ok(());
        };
        self.connection().execute(
            "INSERT INTO cache (key, value) VALUES ('scan', ?1)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![json],
        )?;
        Ok(())
    }

    /// A ultima procura guardada; `None` se nao houver ou nao se conseguir ler.
    pub fn load_scan(&self) -> Result<Option<Library>, StoreError> {
        let json: Option<String> = self
            .connection()
            .query_row("SELECT value FROM cache WHERE key = 'scan'", [], |row| {
                row.get(0)
            })
            .optional()?;
        Ok(json.and_then(|j| serde_json::from_str(&j).ok()))
    }
}

fn migrate(connection: &mut Connection) -> Result<(), StoreError> {
    // Transacao imediata: duas instancias nao migram ao mesmo tempo.
    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let version: i64 = transaction.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let done = usize::try_from(version)
        .ok()
        .filter(|&v| v <= MIGRATIONS.len())
        .ok_or(StoreError::NewerSchema(version))?;
    for migration in &MIGRATIONS[done..] {
        transaction.execute_batch(migration)?;
    }
    transaction.pragma_update(None, "user_version", MIGRATIONS.len() as i64)?;
    transaction.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    #[test]
    fn a_database_from_before_gains_the_new_tables_and_keeps_its_data() {
        let dir = TempDir::new("migrate-added");
        let path = dir.path().join("orbe.db");
        {
            let old = Connection::open(&path).unwrap();
            old.execute_batch(MIGRATIONS[0]).unwrap();
            old.execute_batch(MIGRATIONS[1]).unwrap();
            old.pragma_update(None, "user_version", 2).unwrap();
            old.execute_batch(
                "INSERT INTO games (id, favorite) VALUES ('steam:1', 1);
                 INSERT INTO sessions (game_id, started, seconds) VALUES ('steam:1', 10, 60);
                 INSERT INTO settings (key, value) VALUES ('name', 'Ana');",
            )
            .unwrap();
        }
        let store = Store::open(&path).unwrap();
        let stats = store.stats("steam:1").unwrap();
        assert!(stats.favorite);
        assert_eq!(stats.seconds, 60);
        assert_eq!(store.setting("name").unwrap().as_deref(), Some("Ana"));
        assert!(store.added_games().unwrap().is_empty());
        assert!(store.names().unwrap().is_empty());
    }

    #[test]
    fn added_games_and_new_names_are_kept() {
        let dir = TempDir::new("added-db");
        let path = dir.path().join("orbe.db");
        let game = AddedGame {
            id: "added:c:\\j\\ação.exe".into(),
            name: "Ação".into(),
            exe: "C:\\J\\Ação.exe".into(),
            args: "-x \"a b\"".into(),
            cover: None,
            added: 5,
        };
        {
            let store = Store::open(&path).unwrap();
            store.put_added(&game).unwrap();
            store.record_session(&game.id, 100, 30).unwrap();
            store.set_name("steam:1", Some("Outro")).unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(store.added_games().unwrap(), std::slice::from_ref(&game));
        assert_eq!(store.names().unwrap()["steam:1"], "Outro");

        // Editar substitui; tirar deixa as horas para quando voltar.
        let edited = AddedGame {
            name: "Novo".into(),
            cover: Some("c.png".into()),
            ..game.clone()
        };
        store.put_added(&edited).unwrap();
        assert_eq!(store.added_games().unwrap(), [edited]);
        store.remove_added(&game.id).unwrap();
        assert!(store.added_games().unwrap().is_empty());
        assert_eq!(store.stats(&game.id).unwrap().seconds, 30);
        store.set_name("steam:1", None).unwrap();
        assert!(store.names().unwrap().is_empty());
    }

    #[test]
    fn stats_sessions_and_settings_persist() {
        let temp = TempDir::new("store");
        let path = temp.path().join("sub").join("orbe.db");
        {
            let store = Store::open(&path).unwrap();
            assert_eq!(store.stats("steam:1").unwrap(), Stats::default());
            store.set_favorite("steam:1", true).unwrap();
            store.set_hidden("steam:1", true).unwrap();
            store.set_hidden("steam:1", false).unwrap();
            store.record_session("steam:1", 100, 60).unwrap();
            store.record_session("steam:1", 100, 60).unwrap();
            store.record_session("steam:1", 500, 30).unwrap();
            store
                .record_session("xbox:'; DROP TABLE games;--", 7, 1)
                .unwrap();
            assert_eq!(store.setting("tema").unwrap(), None);
            store.set_setting("tema", "azul").unwrap();
            store.set_setting("tema", "mar").unwrap();
        }
        let store = Store::open(&path).unwrap();
        let expected = Stats {
            favorite: true,
            hidden: false,
            seconds: 90,
            sessions: 2,
            last_played: Some(530),
        };
        assert_eq!(store.stats("steam:1").unwrap(), expected);
        let all = store.all_stats().unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all["steam:1"], expected);
        assert_eq!(all["xbox:'; DROP TABLE games;--"].sessions, 1);
        assert_eq!(store.setting("tema").unwrap().as_deref(), Some("mar"));
        let mode: String = store
            .connection()
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }

    #[test]
    fn scan_cache_round_trip_and_migration_keeps_data() {
        use crate::model::{Art, Game, LaunchTarget, LauncherId, LauncherInfo};

        let temp = TempDir::new("cache");
        let path = temp.path().join("orbe.db");
        {
            // Uma base de dados do primeiro esquema, ja com dados.
            let old = Connection::open(&path).unwrap();
            old.execute_batch(MIGRATIONS[0]).unwrap();
            old.execute_batch(
                "INSERT INTO settings VALUES ('name', 'Ana');
                 INSERT INTO games (id, favorite) VALUES ('steam:1', 1);
                 INSERT INTO sessions (game_id, started, seconds) VALUES ('steam:1', 5, 60);
                 PRAGMA user_version = 1;",
            )
            .unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(store.setting("name").unwrap().as_deref(), Some("Ana"));
        assert!(store.stats("steam:1").unwrap().favorite);
        assert_eq!(store.stats("steam:1").unwrap().seconds, 60);
        assert!(store.load_scan().unwrap().is_none());

        let library = Library {
            games: vec![Game {
                id: "steam:1".into(),
                launcher: LauncherId::Steam,
                name: "Maré".into(),
                install_dir: "C:/jogos/mare".into(),
                size_bytes: Some(1),
                last_played: Some(2),
                launcher_minutes: None,
                launch: LaunchTarget::Uri("steam://rungameid/1".into()),
                art: Art {
                    wide: Some("a.jpg".into()),
                    ..Art::default()
                },
            }],
            launchers: vec![LauncherInfo {
                id: LauncherId::Epic,
                installed: false,
                problems: vec![crate::model::Problem::ScanFailed],
            }],
        };
        store.save_scan(&library).unwrap();
        store.save_scan(&library).unwrap();
        let back = store.load_scan().unwrap().unwrap();
        assert_eq!(back.games, library.games);
        assert_eq!(back.launchers, library.launchers);

        store
            .connection()
            .execute("UPDATE cache SET value = '{estragado'", [])
            .unwrap();
        assert!(store.load_scan().unwrap().is_none());
    }

    #[test]
    fn refuses_a_newer_schema() {
        let temp = TempDir::new("schema");
        let path = temp.path().join("orbe.db");
        Connection::open(&path)
            .unwrap()
            .pragma_update(None, "user_version", 99)
            .unwrap();
        assert!(matches!(
            Store::open(&path),
            Err(StoreError::NewerSchema(99))
        ));
    }

    #[test]
    fn default_path_is_under_local_app_data() {
        // So calcula o caminho; os testes nunca criam essa base de dados.
        if let Some(path) = Store::default_path() {
            assert!(path.ends_with(Path::new("Orbe").join("orbe.db")));
        }
    }
}

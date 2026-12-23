//! Migracao dos dados do nome antigo do programa (Enseada). A base de dados antiga
//! so e lida: nunca se apaga nem se altera.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags};

use crate::store::{DB_FILE, DIR, SCHEMA, StoreError};

const OLD_DIR: &str = "Enseada";
const OLD_FILE: &str = "enseada.db";

/// Se ainda nao houver `base/Orbe/orbe.db` e existir a base antiga, copia-a (com o
/// que estiver no WAL) para um ficheiro temporario, confirma que abre e so depois
/// lhe da o nome final. Devolve se copiou. Em caso de erro nao fica nada a meio.
pub fn import_legacy(base: &Path) -> Result<bool, StoreError> {
    let old = base.join(OLD_DIR).join(OLD_FILE);
    let folder = base.join(DIR);
    let new = folder.join(DB_FILE);
    if new.try_exists()? || !old.is_file() {
        return Ok(false);
    }
    std::fs::create_dir_all(&folder)?;
    let temp = folder.join(format!("{DB_FILE}.importar-{}", std::process::id()));
    discard(&temp);
    let result = copy(&old, &temp).and_then(|()| {
        // Restos de uma base apagada a mao nao se aplicam a copia.
        for suffix in ["-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(sibling(&new, suffix));
        }
        std::fs::rename(&temp, &new).map_err(StoreError::from)
    });
    discard(&temp);
    result.map(|()| true)
}

fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

fn discard(temp: &Path) {
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(sibling(temp, suffix));
    }
}

fn copy(old: &Path, temp: &Path) -> Result<(), StoreError> {
    let source = Connection::open_with_flags(old, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    source.busy_timeout(Duration::from_secs(5))?;
    let mut target = Connection::open(temp)?;
    Backup::new(&source, &mut target)?.run_to_completion(
        i32::MAX,
        Duration::from_millis(100),
        None,
    )?;
    // Um unico ficheiro, sem WAL ao lado, antes de mudar o nome.
    target.pragma_update(None, "journal_mode", "DELETE")?;
    target.close().map_err(|(_, e)| e)?;

    let check = Connection::open(temp)?;
    let health: String = check.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    let version: i64 = check.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    check.close().map_err(|(_, e)| e)?;
    if health != "ok" || !(1..=SCHEMA).contains(&version) {
        return Err(StoreError::Unusable);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;
    use crate::testutil::TempDir;

    fn old_path(base: &Path) -> PathBuf {
        base.join(OLD_DIR).join(OLD_FILE)
    }

    fn new_path(base: &Path) -> PathBuf {
        base.join(DIR).join(DB_FILE)
    }

    fn files(dir: &Path) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };
        entries
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn copies_what_is_still_in_the_wal_and_leaves_the_old_files_alone() {
        let temp = TempDir::new("import");
        let old = old_path(temp.path());
        // Fica aberta: o que se escreveu so esta no WAL.
        let store = Store::open(&old).unwrap();
        store.set_setting("name", "Ana").unwrap();
        store.set_favorite("steam:1", true).unwrap();
        store.record_session("steam:1", 5, 60).unwrap();
        let wal = sibling(&old, "-wal");
        let before = (std::fs::read(&old).unwrap(), std::fs::read(&wal).unwrap());
        assert!(!before.1.is_empty());

        assert!(import_legacy(temp.path()).unwrap());

        assert_eq!(std::fs::read(&old).unwrap(), before.0);
        assert_eq!(std::fs::read(&wal).unwrap(), before.1);
        assert_eq!(files(&temp.path().join(DIR)), [DB_FILE]);
        let new = Store::open(&new_path(temp.path())).unwrap();
        assert_eq!(new.setting("name").unwrap().as_deref(), Some("Ana"));
        assert!(new.stats("steam:1").unwrap().favorite);
        assert_eq!(new.stats("steam:1").unwrap().seconds, 60);
    }

    #[test]
    fn a_corrupt_old_database_leaves_nothing_behind() {
        let temp = TempDir::new("corrupt");
        let old = old_path(temp.path());
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        let junk = vec![0x5a; 9000];
        std::fs::write(&old, &junk).unwrap();

        assert!(import_legacy(temp.path()).is_err());

        assert_eq!(std::fs::read(&old).unwrap(), junk);
        assert!(files(&temp.path().join(DIR)).is_empty());
        // O programa segue com uma base nova.
        let store = Store::open(&new_path(temp.path())).unwrap();
        assert_eq!(store.setting("name").unwrap(), None);
    }

    #[test]
    fn an_existing_new_database_is_not_touched() {
        let temp = TempDir::new("keep");
        Store::open(&old_path(temp.path()))
            .unwrap()
            .set_setting("name", "Velho")
            .unwrap();
        Store::open(&new_path(temp.path()))
            .unwrap()
            .set_setting("name", "Novo")
            .unwrap();
        let before = std::fs::read(new_path(temp.path())).unwrap();

        assert!(!import_legacy(temp.path()).unwrap());

        assert_eq!(std::fs::read(new_path(temp.path())).unwrap(), before);
    }

    #[test]
    fn nothing_to_import() {
        let temp = TempDir::new("none");
        assert!(!import_legacy(temp.path()).unwrap());
        assert!(!temp.path().join(DIR).exists());
    }
}

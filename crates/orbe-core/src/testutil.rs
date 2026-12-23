//! Pasta temporaria para testes, apagada no fim.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use crate::registry::Registry;
use crate::win::Hive;

/// Registo em memoria, sem distincao de maiusculas como o do Windows. Ignora a
/// colmeia: os testes so escrevem chaves que nao se confundem.
#[derive(Default)]
pub(crate) struct FakeRegistry(Vec<(String, String, String)>);

impl FakeRegistry {
    pub fn set(&mut self, key: &str, value: &str, data: &str) {
        self.0.push((key.into(), value.into(), data.into()));
    }
}

impl Registry for FakeRegistry {
    fn string(&self, _: Hive, key: &str, value: &str) -> Option<String> {
        self.0
            .iter()
            .rev()
            .find(|(k, v, _)| k.eq_ignore_ascii_case(key) && v.eq_ignore_ascii_case(value))
            .map(|(_, _, data)| data.clone())
            .filter(|data| !data.is_empty())
    }

    fn subkeys(&self, _: Hive, key: &str) -> Vec<String> {
        let prefix = format!("{key}\\").to_ascii_lowercase();
        let mut found: Vec<String> = Vec::new();
        for (k, _, _) in &self.0 {
            if k.to_ascii_lowercase().starts_with(&prefix) {
                let child = k[prefix.len()..].split('\\').next().unwrap_or_default();
                if !found.iter().any(|f| f.eq_ignore_ascii_case(child)) {
                    found.push(child.into());
                }
            }
        }
        found
    }
}

pub(crate) struct TempDir(PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("orbe-test-{tag}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("criar pasta temporaria");
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn dir(&self, relative: &str) -> PathBuf {
        let path = self.join(relative);
        std::fs::create_dir_all(&path).expect("criar pasta");
        path
    }

    pub fn write(&self, relative: &str, contents: &str) -> PathBuf {
        let path = self.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("criar pasta");
        }
        std::fs::write(&path, contents).expect("escrever ficheiro");
        path
    }

    fn join(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.0.clone(), |path, part| path.join(part))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

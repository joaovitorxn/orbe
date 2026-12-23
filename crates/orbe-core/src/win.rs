//! Pequenos auxiliares do Windows e do sistema de ficheiros.
use std::path::{Path, PathBuf};

use std::time::Instant;

use windows::Win32::Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree};
use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};
use windows::Win32::UI::Shell::CommandLineToArgvW;
use windows::core::{PCWSTR, PWSTR};

#[derive(Clone, Copy)]
pub(crate) enum Hive {
    CurrentUser,
    LocalMachine,
}

impl Hive {
    fn key(self) -> HKEY {
        match self {
            Self::CurrentUser => HKEY_CURRENT_USER,
            Self::LocalMachine => HKEY_LOCAL_MACHINE,
        }
    }
}

/// O inverso de `split_arguments`: aspas so onde sao precisas.
pub(crate) fn join_arguments(args: &[String]) -> String {
    let quote = |arg: &String| {
        if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '"']) {
            return arg.clone();
        }
        let mut out = String::from('"');
        let mut slashes = 0;
        for c in arg.chars() {
            match c {
                '\\' => slashes += 1,
                '"' => {
                    // As barras antes de uma aspa contam a dobrar.
                    out.extend(std::iter::repeat_n('\\', slashes + 1));
                    slashes = 0;
                }
                _ => slashes = 0,
            }
            out.push(c);
        }
        out.extend(std::iter::repeat_n('\\', slashes));
        out.push('"');
        out
    };
    args.iter().map(quote).collect::<Vec<_>>().join(" ")
}

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

pub(crate) fn registry_string(hive: Hive, key: &str, value: &str) -> Option<String> {
    let (key, value) = (wide(key), wide(value));
    let mut buffer = vec![0u16; 2048];
    let mut bytes = (buffer.len() * 2) as u32;
    // SAFETY: os ponteiros apontam para buffers vivos e `bytes` indica o tamanho real.
    let status = unsafe {
        RegGetValueW(
            hive.key(),
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len])).filter(|s| !s.is_empty())
}

pub(crate) fn registry_u32(hive: Hive, key: &str, value: &str) -> Option<u32> {
    let (key, value) = (wide(key), wide(value));
    let mut data = 0u32;
    let mut bytes = 4u32;
    // SAFETY: `data` tem exatamente os 4 bytes indicados em `bytes`.
    let status = unsafe {
        RegGetValueW(
            hive.key(),
            PCWSTR(key.as_ptr()),
            PCWSTR(value.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast()),
            Some(&mut bytes),
        )
    };
    (status == ERROR_SUCCESS).then_some(data)
}

/// Nomes das subchaves; vazio se a chave nao existir.
pub(crate) fn registry_subkeys(hive: Hive, key: &str) -> Vec<String> {
    let key = wide(key);
    let mut handle = HKEY::default();
    // SAFETY: `key` termina em zero e `handle` e um destino valido.
    let status = unsafe {
        RegOpenKeyExW(
            hive.key(),
            PCWSTR(key.as_ptr()),
            None,
            KEY_READ,
            &mut handle,
        )
    };
    if status != ERROR_SUCCESS {
        return Vec::new();
    }
    let mut names = Vec::new();
    for index in 0..10_000 {
        // Os nomes de chave tem no maximo 255 caracteres.
        let mut name = [0u16; 256];
        let mut len = name.len() as u32;
        // SAFETY: `len` indica a capacidade de `name` e `handle` esta aberto.
        let status = unsafe {
            RegEnumKeyExW(
                handle,
                index,
                Some(PWSTR(name.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };
        if status != ERROR_SUCCESS {
            break;
        }
        names.push(String::from_utf16_lossy(&name[..len as usize]));
    }
    // SAFETY: `handle` foi aberto acima e fecha-se uma vez.
    let _ = unsafe { RegCloseKey(handle) };
    names
}

/// Separa uma linha de argumentos como o Windows o faz para os programas.
pub fn split_arguments(line: &str) -> Vec<String> {
    if line.trim().is_empty() {
        return Vec::new();
    }
    // O primeiro elemento segue outras regras: poe-se um nome qualquer.
    let line = wide(&format!("x {line}"));
    let mut count = 0i32;
    // SAFETY: `line` termina em zero e `count` e um destino valido.
    let list = unsafe { CommandLineToArgvW(PCWSTR(line.as_ptr()), &mut count) };
    if list.is_null() {
        return Vec::new();
    }
    let arguments = (1..usize::try_from(count).unwrap_or(0))
        // SAFETY: a lista tem `count` textos terminados em zero.
        .map(|i| String::from_utf16_lossy(unsafe { (*list.add(i)).as_wide() }))
        .collect();
    // SAFETY: a lista foi pedida ao sistema e liberta-se uma vez.
    let _ = unsafe { LocalFree(Some(HLOCAL(list.cast()))) };
    arguments
}

/// Raizes dos discos locais (fixos e removiveis), sem tocar em unidades de rede.
pub(crate) fn local_drives() -> Vec<PathBuf> {
    const REMOVABLE: u32 = 2;
    const FIXED: u32 = 3;
    // SAFETY: chamada sem argumentos.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| {
            let root = format!("{}:\\", char::from(b'A' + i));
            let name = wide(&root);
            // SAFETY: `name` termina em zero e vive durante a chamada.
            let kind = unsafe { GetDriveTypeW(PCWSTR(name.as_ptr())) };
            matches!(kind, REMOVABLE | FIXED).then(|| PathBuf::from(root))
        })
        .collect()
}

/// Remove o prefixo `\\?\` devolvido por `canonicalize`.
pub(crate) fn simplify(path: &Path) -> String {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
    }
}

/// Le um ficheiro de texto em UTF-8 ou UTF-16 (com BOM), ate 16 MiB.
pub(crate) fn read_text(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 16 * 1024 * 1024 {
        return None;
    }
    Some(decode_text(&std::fs::read(path).ok()?))
}

pub(crate) fn decode_text(bytes: &[u8]) -> String {
    let utf16 = |data: &[u8], from: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = data.as_chunks::<2>().0.iter().map(|&c| from(c)).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Soma dos tamanhos dos ficheiros. `None` se alguma parte nao puder ser lida.
pub(crate) fn dir_size(root: &Path) -> Option<u64> {
    dir_size_until(root, None)
}

/// Como `dir_size`, desistindo depois do prazo.
pub(crate) fn dir_size_until(root: &Path, deadline: Option<Instant>) -> Option<u64> {
    let mut total = 0u64;
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        if deadline.is_some_and(|d| Instant::now() >= d) {
            return None;
        }
        for entry in std::fs::read_dir(dir).ok()? {
            let entry = entry.ok()?;
            let kind = entry.file_type().ok()?;
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() {
                total += entry.metadata().ok()?.len();
            }
        }
    }
    Some(total)
}

#[cfg(test)]
mod join_tests {
    use super::*;

    #[test]
    fn joined_arguments_split_back_the_same() {
        let cases: [&[&str]; 4] = [
            &["-a", "b c", ""],
            &[r"C:\Pasta com espaço\", r#"diz "olá""#],
            &[r#"\\""#, r"fim\", "tab\there"],
            &[],
        ];
        for case in cases {
            let args: Vec<String> = case.iter().map(|s| s.to_string()).collect();
            assert_eq!(split_arguments(&join_arguments(&args)), args);
        }
    }
}

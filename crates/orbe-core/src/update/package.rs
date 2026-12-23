//! Conferir o que se descarregou: SHA-256, o zip, o cabecalho do executavel e a
//! versao que ele diz ter. Nada disto corre o executavel.

use std::path::Path;

use windows::Win32::Security::Cryptography::{
    BCRYPT_SHA256_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom, BCryptHash,
};
use windows::Win32::Storage::FileSystem::{
    FILE_VER_GET_NEUTRAL, GetFileVersionInfoExW, GetFileVersionInfoSizeExW, VS_FIXEDFILEINFO,
    VerQueryValueW,
};
use windows::core::{PCWSTR, w};

use super::{UpdateError, Version};
use crate::win::wide;

pub(super) fn sha256(data: &[u8]) -> Result<[u8; 32], UpdateError> {
    let mut out = [0; 32];
    // SAFETY: o pseudo-identificador do SHA-256 dispensa abrir o algoritmo.
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) };
    status
        .ok()
        .map_err(|e| std::io::Error::other(e.message()))?;
    Ok(out)
}

/// 16 algarismos ao acaso, para nomes que ninguem adivinha.
pub(super) fn random_hex() -> Result<String, UpdateError> {
    let mut bytes = [0; 8];
    // SAFETY: preenche o buffer dado com o gerador do sistema.
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }
        .ok()
        .map_err(|e| std::io::Error::other(e.message()))?;
    Ok(format!("{:016x}", u64::from_le_bytes(bytes)))
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn size_at(data: &[u8], at: usize) -> Option<usize> {
    usize::try_from(u32_at(data, at)?).ok()
}

struct Entry {
    method: u16,
    crc: u32,
    packed: usize,
    size: usize,
    /// Onde esta o cabecalho local.
    at: usize,
}

/// Procura no diretorio central as entradas com este nome exato (sem pastas).
fn find(zip: &[u8], name: &str) -> Result<Option<Entry>, UpdateError> {
    let broken = || UpdateError::Archive("estragado");
    // O fim do diretorio: 22 bytes e um comentario de ate 64 KiB.
    let last = zip.len().checked_sub(22).ok_or_else(broken)?;
    let end = (last.saturating_sub(0xffff)..=last)
        .rev()
        .find(|&i| zip[i..].starts_with(b"PK\x05\x06"))
        .ok_or_else(broken)?;
    let count = u16_at(zip, end + 10).ok_or_else(broken)?;
    let mut at = size_at(zip, end + 16).ok_or_else(broken)?;
    let mut found = None;
    for _ in 0..count {
        if !zip.get(at..).is_some_and(|z| z.starts_with(b"PK\x01\x02")) {
            return Err(broken());
        }
        let field = |o| u16_at(zip, at + o).ok_or_else(broken);
        let long = |o| size_at(zip, at + o).ok_or_else(broken);
        let flags = field(8)?;
        let n = usize::from(field(28)?);
        let skip = n + usize::from(field(30)?) + usize::from(field(32)?);
        if zip.get(at + 46..at + 46 + n).ok_or_else(broken)? == name.as_bytes() {
            if found.is_some() {
                return Err(UpdateError::Archive("entrada repetida"));
            }
            if flags & 1 != 0 {
                return Err(UpdateError::Archive("cifrado"));
            }
            found = Some(Entry {
                method: field(10)?,
                crc: u32_at(zip, at + 16).ok_or_else(broken)?,
                packed: long(20)?,
                size: long(24)?,
                at: long(42)?,
            });
        }
        at += 46 + skip;
    }
    Ok(found)
}

/// O conteudo da entrada `name`, com o tamanho e o CRC conferidos.
pub(super) fn entry(zip: &[u8], name: &str, limit: usize) -> Result<Option<Vec<u8>>, UpdateError> {
    let broken = || UpdateError::Archive("estragado");
    let Some(e) = find(zip, name)? else {
        return Ok(None);
    };
    if e.size > limit {
        return Err(UpdateError::Archive("demasiado grande"));
    }
    if !zip
        .get(e.at..)
        .is_some_and(|z| z.starts_with(b"PK\x03\x04"))
    {
        return Err(broken());
    }
    let n = usize::from(u16_at(zip, e.at + 26).ok_or_else(broken)?);
    let extra = usize::from(u16_at(zip, e.at + 28).ok_or_else(broken)?);
    let start = e.at + 30 + n + extra;
    let packed = start
        .checked_add(e.packed)
        .and_then(|end| zip.get(start..end))
        .ok_or_else(broken)?;
    let data = match e.method {
        0 => packed.to_vec(),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(packed, e.size)
            .map_err(|_| broken())?,
        _ => return Err(UpdateError::Archive("compressão desconhecida")),
    };
    if data.len() != e.size || crc32fast::hash(&data) != e.crc {
        return Err(UpdateError::Archive("tamanho ou CRC errados"));
    }
    Ok(Some(data))
}

/// Um programa (nao uma biblioteca) de 64 bits para x64.
pub(super) fn check_x64(data: &[u8]) -> Result<(), UpdateError> {
    let ok = || {
        let pe = size_at(data, 0x3c)?;
        let header = data.get(pe..pe.checked_add(26)?)?;
        let flags = u16_at(header, 22)?;
        Some(
            data.starts_with(b"MZ")
                && header.starts_with(b"PE\0\0")
                && u16_at(header, 4)? == 0x8664
                && flags & 0x0002 != 0
                && flags & 0x2000 == 0
                && u16_at(header, 24)? == 0x20b,
        )
    };
    if ok() == Some(true) {
        Ok(())
    } else {
        Err(UpdateError::Program("não é um programa x64"))
    }
}

/// A versao do recurso `VERSIONINFO` de um ficheiro.
pub(super) fn file_version(path: &Path) -> Option<Version> {
    let path = wide(&path.to_string_lossy());
    // SAFETY: o caminho termina em zero; o buffer tem o tamanho pedido pelo
    // sistema e o ponteiro devolvido aponta para dentro dele.
    unsafe {
        // So o ficheiro em si: nunca o recurso de outro idioma ao lado.
        let mut ignored = 0;
        let size =
            GetFileVersionInfoSizeExW(FILE_VER_GET_NEUTRAL, PCWSTR(path.as_ptr()), &mut ignored);
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        GetFileVersionInfoExW(
            FILE_VER_GET_NEUTRAL,
            PCWSTR(path.as_ptr()),
            None,
            size,
            data.as_mut_ptr().cast(),
        )
        .ok()?;
        let mut info = std::ptr::null_mut();
        let mut length = 0u32;
        let found = VerQueryValueW(data.as_ptr().cast(), w!("\\"), &mut info, &mut length);
        if !found.as_bool() || (length as usize) < size_of::<VS_FIXEDFILEINFO>() {
            return None;
        }
        let info = info.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        Some(Version(
            (info.dwFileVersionMS >> 16) as u16,
            info.dwFileVersionMS as u16,
            (info.dwFileVersionLS >> 16) as u16,
        ))
    }
}

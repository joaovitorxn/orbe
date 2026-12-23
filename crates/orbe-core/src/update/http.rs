//! GET com o WinHTTP do Windows (o TLS, os certificados e o proxy do sistema).
//! Os redirecionamentos seguem-se aqui, um a um, para cada destino ser conferido.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use windows::Win32::Networking::WinHttp::*;
use windows::core::{PCWSTR, w};

use super::UpdateError;
use super::release::{Endpoint, Url};
use crate::win::wide;

const HOPS: usize = 5;

/// Um identificador do WinHTTP, fechado ao sair.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Handle, UpdateError> {
        if raw.is_null() {
            Err(offline(windows::core::Error::from_thread()))
        } else {
            Ok(Handle(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: criado pelo WinHTTP e fechado so aqui.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn offline(e: windows::core::Error) -> UpdateError {
    UpdateError::Offline(e.code().to_string())
}

fn option(handle: &Handle, option: u32, value: u32) -> Result<(), UpdateError> {
    // SAFETY: o identificador esta vivo e o valor tem os 4 bytes pedidos.
    unsafe { WinHttpSetOption(Some(handle.0), option, Some(&value.to_ne_bytes())) }.map_err(offline)
}

/// A ligacao e o pedido. Os campos fecham-se pela ordem em que estao.
struct Answer {
    request: Handle,
    _connection: Handle,
    _session: Handle,
}

fn send(url: &Url, agent: &str) -> Result<Answer, UpdateError> {
    let agent = wide(agent);
    let host = wide(&url.host);
    let path = wide(&url.path);
    let access = if url.tls {
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
    } else {
        // So o servidor de testes, neste PC.
        WINHTTP_ACCESS_TYPE_NO_PROXY
    };
    let flags = if url.tls {
        WINHTTP_FLAG_SECURE
    } else {
        WINHTTP_OPEN_REQUEST_FLAGS(0)
    };
    // SAFETY: os textos terminam em zero e vivem durante as chamadas; os
    // identificadores pertencem a `Handle`, que os fecha.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            PCWSTR(agent.as_ptr()),
            access,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 20_000).map_err(offline)?;
        let connection = Handle::new(WinHttpConnect(
            session.0,
            PCWSTR(host.as_ptr()),
            url.port,
            0,
        ))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            flags,
        ))?;
        option(
            &request,
            WINHTTP_OPTION_REDIRECT_POLICY,
            WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
        )?;
        // Sem cookies e sem credenciais do Windows: nada identifica o PC.
        option(
            &request,
            WINHTTP_OPTION_DISABLE_FEATURE,
            WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION,
        )?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(offline)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(offline)?;
        Ok(Answer {
            request,
            _connection: connection,
            _session: session,
        })
    }
}

fn number(request: &Handle, what: u32) -> Option<u32> {
    let mut value = 0u32;
    let mut size = 4u32;
    // SAFETY: `value` tem os 4 bytes indicados em `size`.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            what | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut value).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .ok()?;
    Some(value)
}

fn text(request: &Handle, what: u32) -> Option<String> {
    let mut buffer = vec![0u16; 8192];
    let mut size = (buffer.len() * 2) as u32;
    // SAFETY: `size` e o tamanho do buffer em bytes.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            what,
            PCWSTR::null(),
            Some(buffer.as_mut_ptr().cast()),
            &mut size,
            std::ptr::null_mut(),
        )
    }
    .ok()?;
    Some(String::from_utf16_lossy(&buffer[..size as usize / 2]))
}

/// Entrega o corpo a `sink`, no maximo `limit` bytes; um corpo maior, ou diferente
/// do que o servidor anunciou, e recusado.
pub(super) fn get(
    url: &Url,
    endpoint: &Endpoint,
    agent: &str,
    limit: u64,
    cancel: &AtomicBool,
    deadline: Instant,
    sink: &mut dyn FnMut(&[u8]) -> std::io::Result<()>,
) -> Result<(), UpdateError> {
    let check = || {
        if cancel.load(Ordering::Relaxed) {
            Err(UpdateError::Cancelled)
        } else if Instant::now() > deadline {
            Err(UpdateError::Offline("demorou demais".into()))
        } else {
            Ok(())
        }
    };
    let mut url = url.clone();
    for _ in 0..=HOPS {
        check()?;
        let answer = send(&url, agent)?;
        let request = &answer.request;
        let status = number(request, WINHTTP_QUERY_STATUS_CODE).unwrap_or(0);
        if matches!(status, 301 | 302 | 303 | 307 | 308) {
            url = text(request, WINHTTP_QUERY_LOCATION)
                .and_then(|to| endpoint.redirect(&url, &to))
                .ok_or(UpdateError::Address)?;
            continue;
        }
        if status != 200 {
            return Err(UpdateError::Server(status));
        }
        let announced = number(request, WINHTTP_QUERY_CONTENT_LENGTH).map(u64::from);
        if announced.is_some_and(|n| n > limit) {
            return Err(UpdateError::Size);
        }
        let mut buffer = vec![0u8; 64 * 1024];
        let mut total = 0u64;
        loop {
            check()?;
            let mut read = 0u32;
            // SAFETY: o buffer tem o tamanho indicado; o pedido esta aberto.
            unsafe {
                WinHttpReadData(
                    request.0,
                    buffer.as_mut_ptr().cast(),
                    buffer.len() as u32,
                    &mut read,
                )
            }
            .map_err(offline)?;
            if read == 0 {
                break;
            }
            total += u64::from(read);
            if total > limit {
                return Err(UpdateError::Size);
            }
            sink(&buffer[..read as usize])?;
        }
        if announced.is_some_and(|n| n != total) {
            return Err(UpdateError::Size);
        }
        return Ok(());
    }
    Err(UpdateError::Address)
}

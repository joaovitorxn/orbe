//! A parte sem efeitos: versoes, enderecos aceites e a resposta da API.

use serde::Deserialize;

use super::{MAX_ZIP, UpdateError};

const API: &str = "https://api.github.com/repos/joaovitorxn/orbe/releases/latest";

/// `MAJOR.MINOR.PATCH`, sem pre-lancamentos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u16, pub u16, pub u16);

impl Version {
    /// Com ou sem `v`. Qualquer outra forma (pre-lancamento, zeros a esquerda,
    /// partes a mais) nao e uma versao.
    pub fn parse(text: &str) -> Option<Version> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let part = |p: &str| {
            let plain = !p.is_empty()
                && p.bytes().all(|b| b.is_ascii_digit())
                && (p == "0" || !p.starts_with('0'));
            plain.then(|| p.parse::<u16>().ok()).flatten()
        };
        let mut parts = text.split('.');
        let v = Version(
            part(parts.next()?)?,
            part(parts.next()?)?,
            part(parts.next()?)?,
        );
        parts.next().is_none().then_some(v)
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Um endereco ja conferido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Url {
    pub tls: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

/// De onde se atualiza, e portanto que enderecos se aceitam. No programa publicado
/// so existe o do GitHub; o local (testes) nem sequer e compilado.
#[derive(Debug, Clone)]
pub struct Endpoint {
    api: String,
    local: bool,
}

impl Endpoint {
    pub fn github() -> Endpoint {
        Endpoint {
            api: API.into(),
            local: false,
        }
    }

    /// Um servidor de testes em `http://127.0.0.1:PORTA/…`; so isso se aceita.
    #[cfg(any(test, debug_assertions, feature = "update-test"))]
    pub fn local(api: &str) -> Option<Endpoint> {
        let endpoint = Endpoint {
            api: api.into(),
            local: true,
        };
        endpoint.url(api).map(|_| endpoint)
    }

    pub(super) fn api(&self) -> Result<Url, UpdateError> {
        self.url(&self.api).ok_or(UpdateError::Address)
    }

    /// HTTPS e um dos tres anfitrioes do GitHub, sem porta nem utilizador.
    pub(super) fn url(&self, text: &str) -> Option<Url> {
        if text.len() > 4096 || !text.bytes().all(|b| b.is_ascii_graphic()) {
            return None;
        }
        #[cfg(any(test, debug_assertions, feature = "update-test"))]
        if self.local {
            return local_url(text);
        }
        if self.local {
            return None;
        }
        let rest = text.strip_prefix("https://")?;
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (authority, path) = rest.split_at(end);
        let host = authority
            .strip_suffix(":443")
            .unwrap_or(authority)
            .to_ascii_lowercase();
        let plain = host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'));
        let known = host == "github.com"
            || host == "api.github.com"
            || host.ends_with(".githubusercontent.com");
        (plain && known).then(|| Url {
            tls: true,
            host,
            port: 443,
            path: request_path(path),
        })
    }

    /// O destino de um redirecionamento a partir de `from`.
    pub(super) fn redirect(&self, from: &Url, location: &str) -> Option<Url> {
        if location.starts_with('/') && !location.starts_with("//") {
            let scheme = if from.tls { "https" } else { "http" };
            return self.url(&format!("{scheme}://{}:{}{location}", from.host, from.port));
        }
        self.url(location)
    }
}

fn request_path(path: &str) -> String {
    let path = path.split('#').next().unwrap_or("");
    if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    }
}

#[cfg(any(test, debug_assertions, feature = "update-test"))]
fn local_url(text: &str) -> Option<Url> {
    let rest = text.strip_prefix("http://127.0.0.1:")?;
    let end = rest.find('/').unwrap_or(rest.len());
    let (port, path) = rest.split_at(end);
    Some(Url {
        tls: false,
        host: "127.0.0.1".into(),
        port: port.parse().ok()?,
        path: request_path(path),
    })
}

/// Uma versao nova, com tudo o que e preciso para a conferir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub(super) url: Url,
    pub size: u64,
    pub(super) sha256: [u8; 32],
}

#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}

fn digest(text: &str) -> Option<[u8; 32]> {
    let hex = text.strip_prefix("sha256:")?;
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0; 32];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// `None`: nada de novo (igual, mais antiga, rascunho, pre-lancamento ou etiqueta
/// que nao e uma versao).
pub(super) fn parse(
    body: &[u8],
    current: Version,
    endpoint: &Endpoint,
) -> Result<Option<Release>, UpdateError> {
    let answer: Answer =
        serde_json::from_slice(body).map_err(|_| UpdateError::Release("resposta ilegível"))?;
    if answer.draft || answer.prerelease {
        return Ok(None);
    }
    let Some(version) = Version::parse(&answer.tag_name).filter(|&v| v > current) else {
        return Ok(None);
    };
    let name = format!("orbe-{version}-windows-x64.zip");
    let mut found = answer.assets.iter().filter(|a| a.name == name);
    let (Some(asset), None) = (found.next(), found.next()) else {
        return Err(UpdateError::Release("sem o ficheiro esperado"));
    };
    if asset.size == 0 || asset.size > MAX_ZIP {
        return Err(UpdateError::Size);
    }
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(digest)
        .ok_or(UpdateError::Release("sem SHA-256"))?;
    let url = endpoint
        .url(&asset.browser_download_url)
        .ok_or(UpdateError::Address)?;
    Ok(Some(Release {
        version,
        url,
        size: asset.size,
        sha256,
    }))
}

#[cfg(any(test, debug_assertions, feature = "update-test"))]
impl Release {
    /// Uma versao achada, para os testes dos ecras (nao se descarrega).
    pub fn sample(version: Version, size: u64) -> Release {
        Release {
            version,
            url: Url {
                tls: false,
                host: "127.0.0.1".into(),
                port: 9,
                path: "/".into(),
            },
            size,
            sha256: [0; 32],
        }
    }
}

//! Tudo contra um servidor em 127.0.0.1: nada sai deste PC. Como "programa novo"
//! serve o `whoami.exe` do Windows, que e x64 e tem recurso de versao.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;

const OLD: Version = Version(0, 1, 0);

/// Troca e arranca, sem base de dados.
fn apply(package: Package, exe: &Path) -> Result<(), UpdateError> {
    let pending = swap_in(package, exe)?
        .start(&[], None, &scratch("sem-base"))
        .map_err(|f| f.error)?;
    pending
        .wait(Duration::from_secs(30))
        .map(drop)
        .map_err(|f| f.error)
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "orbe-upd-{}-{name} com espaço ção",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Uma pasta so deste pedido: os testes correm ao mesmo tempo.
fn scratch(name: &str) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    temp(&format!("{name}-{n}"))
}

fn system_program() -> Vec<u8> {
    let windows = PathBuf::from(std::env::var_os("WINDIR").unwrap());
    std::fs::read(windows.join(r"System32\whoami.exe")).unwrap()
}

/// A de uma copia: na propria pasta do Windows ele responde com outra.
fn program_version() -> Version {
    static VERSION: std::sync::OnceLock<Version> = std::sync::OnceLock::new();
    *VERSION.get_or_init(|| {
        let dir = temp("versao-do-programa");
        let copy = dir.join("orbe.exe");
        std::fs::write(&copy, system_program()).unwrap();
        let version = package::file_version(&copy).unwrap();
        let _ = std::fs::remove_dir_all(dir);
        version
    })
}

/// Um zip como o `Compress-Archive` faz: entradas simples, comprimidas ou nao.
fn zip(entries: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let packed = if deflate {
            miniz_oxide::deflate::compress_to_vec(data, 6)
        } else {
            data.to_vec()
        };
        let at = out.len() as u32;
        let mut shared = Vec::new();
        for v in [20u16, 0, if deflate { 8 } else { 0 }, 0, 0] {
            shared.extend(v.to_le_bytes());
        }
        shared.extend(crc32fast::hash(data).to_le_bytes());
        shared.extend((packed.len() as u32).to_le_bytes());
        shared.extend((data.len() as u32).to_le_bytes());
        shared.extend((name.len() as u16).to_le_bytes());
        shared.extend(0u16.to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&shared);
        out.extend(name.as_bytes());
        out.extend(&packed);
        central.extend(b"PK\x01\x02");
        central.extend(20u16.to_le_bytes());
        central.extend(&shared);
        central.extend([0; 10]);
        central.extend(at.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let start = out.len() as u32;
    let n = entries.len() as u16;
    out.extend(&central);
    out.extend(b"PK\x05\x06\0\0\0\0");
    out.extend(n.to_le_bytes());
    out.extend(n.to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

#[derive(Clone)]
struct Reply {
    status: u32,
    headers: String,
    body: Vec<u8>,
    /// O `Content-Length` anunciado; `None` = o certo.
    length: Option<usize>,
    /// Manda aos bocados, devagar.
    slow: bool,
}

fn ok(body: Vec<u8>) -> Reply {
    Reply {
        status: 200,
        headers: String::new(),
        body,
        length: None,
        slow: false,
    }
}

fn moved(to: &str) -> Reply {
    Reply {
        status: 302,
        headers: format!("Location: {to}\r\n"),
        ..ok(Vec::new())
    }
}

struct Server {
    base: String,
    routes: Arc<Mutex<Vec<(String, Reply)>>>,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let routes: Arc<Mutex<Vec<(String, Reply)>>> = Arc::default();
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let (r, s) = (routes.clone(), seen.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { break };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request = String::new();
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    request.push_str(&line);
                }
                let path = request.split(' ').nth(1).unwrap_or("").to_string();
                s.lock().unwrap().push(request);
                let reply = r
                    .lock()
                    .unwrap()
                    .iter()
                    .rev()
                    .find(|x| x.0 == path)
                    .map(|x| x.1.clone());
                let reply = reply.unwrap_or(Reply {
                    status: 404,
                    ..ok(Vec::new())
                });
                let head = format!(
                    "HTTP/1.1 {} X\r\nConnection: close\r\n{}Content-Length: {}\r\n\r\n",
                    reply.status,
                    reply.headers,
                    reply.length.unwrap_or(reply.body.len())
                );
                let _ = stream.write_all(head.as_bytes());
                if reply.slow {
                    for part in reply.body.chunks(1024) {
                        if stream.write_all(part).is_err() {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                } else {
                    let _ = stream.write_all(&reply.body);
                }
                let _ = stream.shutdown(std::net::Shutdown::Write);
                let _ = stream.read(&mut [0; 16]);
            }
        });
        Server { base, routes, seen }
    }

    fn route(&self, path: &str, reply: Reply) {
        self.routes.lock().unwrap().push((path.into(), reply));
    }

    fn endpoint(&self) -> Endpoint {
        Endpoint::local(&format!("{}/latest", self.base)).unwrap()
    }

    fn release(&self, tag: &str, name: &str, size: usize, digest: &str) -> Vec<u8> {
        format!(
            r#"{{"tag_name":"{tag}","draft":false,"prerelease":false,"assets":[{{"name":"{name}","size":{size},"digest":{digest},"browser_download_url":"{}/zip"}}]}}"#,
            self.base
        )
        .into_bytes()
    }

    /// Publica `bytes` como o zip da versao `v`.
    fn publish(&self, v: Version, bytes: &[u8]) {
        let digest = format!("\"sha256:{}\"", hex(&package::sha256(bytes).unwrap()));
        let name = format!("orbe-{v}-windows-x64.zip");
        self.route(
            "/latest",
            ok(self.release(&format!("v{v}"), &name, bytes.len(), &digest)),
        );
        self.route("/zip", ok(bytes.to_vec()));
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn good_zip() -> Vec<u8> {
    let program = system_program();
    zip(
        &[
            ("LICENSE", b"GNU GENERAL PUBLIC LICENSE nova"),
            ("LEIA-ME.txt", b"Orbe novo"),
            ("orbe.exe", &program),
        ],
        true,
    )
}

fn fetch(server: &Server, folder: &Path) -> Result<Package, UpdateError> {
    let release = check(&server.endpoint(), OLD)?.expect("versao nova");
    download(
        &server.endpoint(),
        &release,
        OLD,
        folder,
        &AtomicBool::new(false),
        &|_| {},
    )
}

/// Falhou, e nao ficou nada na pasta das descargas.
fn refused(server: &Server, name: &str) -> UpdateError {
    let folder = temp(name);
    let e = fetch(server, &folder).expect_err("devia recusar");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "{e}");
    let _ = std::fs::remove_dir_all(folder);
    e
}

#[test]
fn versions_are_strict_and_compare_by_number() {
    assert_eq!(Version::parse("v0.1.1"), Some(Version(0, 1, 1)));
    assert_eq!(Version::parse("1.20.300"), Some(Version(1, 20, 300)));
    for bad in [
        "",
        "v",
        "1.2",
        "1.2.3.4",
        "1.2.3-rc1",
        "1.2.3+build",
        "01.2.3",
        "1.2.x",
        "vv1.2.3",
        " 1.2.3",
        "1.2.70000",
        "-1.2.3",
    ] {
        assert_eq!(Version::parse(bad), None, "{bad}");
    }
    assert!(Version(0, 10, 0) > Version(0, 9, 9));
    assert!(Version(1, 0, 0) > Version(0, 99, 99));
}

#[test]
fn only_github_over_https_is_accepted() {
    let e = Endpoint::github();
    for good in [
        "https://github.com/a/b/releases/download/v1/x.zip",
        "https://api.github.com/repos/a/b",
        "https://release-assets.githubusercontent.com/x?sig=a%20b&y=/",
        "https://objects.githubusercontent.com:443/x",
    ] {
        assert!(e.url(good).is_some(), "{good}");
    }
    for bad in [
        "http://github.com/x",
        "http://127.0.0.1:80/x",
        "https://evil.com/x",
        "https://github.com.evil.com/x",
        "https://evilgithub.com/x",
        "https://evilgithubusercontent.com/x",
        "https://githubusercontent.com/x",
        "https://github.com@evil.com/x",
        "https://evil.com@github.com/x",
        "https://github.com:8443/x",
        "https://github.com\\@evil.com/x",
        "https://evil.com?.githubusercontent.com/x",
        "https://evil.com#.githubusercontent.com/x",
        "ftp://github.com/x",
        "//github.com/x",
    ] {
        assert_eq!(e.url(bad), None, "{bad}");
    }
    let from = e.url("https://github.com/a").unwrap();
    assert_eq!(e.redirect(&from, "/b").unwrap().host, "github.com");
    assert_eq!(e.redirect(&from, "//evil.com/b"), None);
    assert_eq!(e.redirect(&from, "http://github.com/b"), None);
    assert_eq!(Endpoint::local("http://example.com:80/x").map(|_| ()), None);
}

#[test]
fn only_a_newer_complete_release_is_offered() {
    let server = Server::start();
    let e = server.endpoint();
    let digest = format!("\"sha256:{}\"", "ab".repeat(32));
    let name = "orbe-0.2.0-windows-x64.zip";
    let parse = |body: Vec<u8>| release::parse(&body, OLD, &e);
    let good = server.release("v0.2.0", name, 10, &digest);
    assert_eq!(
        parse(good.clone()).unwrap().unwrap().version,
        Version(0, 2, 0)
    );
    let text = String::from_utf8(good).unwrap();
    for (from, to) in [
        ("\"draft\":false", "\"draft\":true"),
        ("\"prerelease\":false", "\"prerelease\":true"),
    ] {
        assert_eq!(parse(text.replace(from, to).into_bytes()).unwrap(), None);
    }
    for tag in ["v0.1.0", "v0.0.9", "v0.2.0-beta", "latest", "v0.2"] {
        assert_eq!(
            parse(server.release(tag, name, 10, &digest)).unwrap(),
            None,
            "{tag}"
        );
    }
    for bad in [
        server.release("v0.2.0", "orbe-0.2.1-windows-x64.zip", 10, &digest),
        server.release("v0.2.0", "Orbe-0.2.0-windows-x64.zip", 10, &digest),
        server.release("v0.2.0", name, 0, &digest),
        server.release("v0.2.0", name, (MAX_ZIP + 1) as usize, &digest),
        server.release("v0.2.0", name, 10, "null"),
        server.release("v0.2.0", name, 10, "\"md5:00\""),
        server.release("v0.2.0", name, 10, "\"sha256:abc\""),
        b"<html>".to_vec(),
        text.replace(&server.base, "https://evil.com").into_bytes(),
    ] {
        assert!(
            parse(bad.clone()).is_err(),
            "{}",
            String::from_utf8_lossy(&bad)
        );
    }
}

#[test]
fn a_good_download_is_verified_and_the_request_says_only_the_version() {
    let server = Server::start();
    let v = program_version();
    server.publish(v, &good_zip());
    // Como no GitHub: o ficheiro vem depois de um redirecionamento.
    server.route("/zip", moved(&format!("{}/real", server.base)));
    server.route("/real", ok(good_zip()));
    let folder = temp("bom");
    let package = fetch(&server, &folder).unwrap();
    assert_eq!(package.version, v);
    assert_eq!(package.program, system_program());
    assert_eq!(package.texts.len(), 2);
    drop(package);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    let seen = server.seen.lock().unwrap();
    assert_eq!(seen.len(), 3);
    for request in seen.iter() {
        let mut names: Vec<&str> = request
            .lines()
            .skip(1)
            .filter_map(|l| l.split_once(':').map(|h| h.0))
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["Connection", "Host", "User-Agent"], "{request}");
        assert!(request.contains("User-Agent: Orbe/0.1.0\r\n"), "{request}");
    }
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn whatever_does_not_match_is_refused() {
    let server = Server::start();
    let v = program_version();
    let zip_ = good_zip();
    server.publish(v, &zip_);

    let mut other = zip_.clone();
    other[40] ^= 1;
    server.route("/zip", ok(other));
    assert!(matches!(refused(&server, "hash"), UpdateError::Hash));

    // Cortado: com o tamanho certo anunciado, e sem ele bater.
    let half = zip_[..zip_.len() / 2].to_vec();
    server.route(
        "/zip",
        Reply {
            length: Some(zip_.len()),
            ..ok(half.clone())
        },
    );
    assert!(matches!(
        refused(&server, "cortado"),
        UpdateError::Size | UpdateError::Offline(_)
    ));
    server.route("/zip", ok(half));
    assert!(matches!(refused(&server, "curto"), UpdateError::Size));

    let mut long = zip_.clone();
    long.extend([0; 100]);
    server.route("/zip", ok(long));
    assert!(matches!(refused(&server, "grande"), UpdateError::Size));

    for (to, name) in [
        ("https://evil.com/x", "outro-anfitriao"),
        ("http://evil.com/x", "sem-tls"),
        ("http://localhost:1/x", "outro-nome"),
        ("https://github.com/x", "fora-do-teste"),
    ] {
        server.route("/zip", moved(to));
        assert!(
            matches!(refused(&server, name), UpdateError::Address),
            "{to}"
        );
    }
    server.route("/zip", moved(&format!("{}/zip", server.base)));
    assert!(matches!(refused(&server, "voltas"), UpdateError::Address));
}

#[test]
fn a_bad_zip_or_program_is_refused() {
    let v = program_version();
    let program = system_program();
    let mut broken_crc = zip(&[("orbe.exe", &program)], false);
    broken_crc[30 + 8 + 100] ^= 1;
    let dll = {
        let mut p = program.clone();
        let pe = u32::from_le_bytes(p[0x3c..0x40].try_into().unwrap()) as usize;
        p[pe + 23] |= 0x20;
        p
    };
    let x86 = {
        let mut p = program.clone();
        let pe = u32::from_le_bytes(p[0x3c..0x40].try_into().unwrap()) as usize;
        p[pe + 4..pe + 6].copy_from_slice(&0x14cu16.to_le_bytes());
        p
    };
    let cases: [(&str, Vec<u8>); 7] = [
        ("sem-zip", b"isto nao e um zip, mas e comprido".to_vec()),
        ("crc", broken_crc),
        ("sem-programa", zip(&[("Orbe.exe.txt", &program)], true)),
        (
            "so-caminhos",
            zip(
                &[
                    ("../orbe.exe", &program),
                    (r"..\orbe.exe", &program),
                    ("bin/orbe.exe", &program),
                ],
                true,
            ),
        ),
        (
            "duas-vezes",
            zip(&[("orbe.exe", &program), ("orbe.exe", &program)], true),
        ),
        ("biblioteca", zip(&[("orbe.exe", &dll)], true)),
        ("x86", zip(&[("orbe.exe", &x86)], true)),
    ];
    for (name, bytes) in cases {
        let server = Server::start();
        server.publish(v, &bytes);
        let e = refused(&server, name);
        assert!(
            matches!(e, UpdateError::Archive(_) | UpdateError::Program(_)),
            "{name}: {e}"
        );
    }
    // Um programa verdadeiro com outra versao.
    let server = Server::start();
    server.publish(Version(v.0, v.1, v.2 + 1), &good_zip());
    assert!(matches!(
        refused(&server, "versao"),
        UpdateError::Program(_)
    ));
}

#[test]
fn a_path_in_the_zip_is_never_written() {
    let server = Server::start();
    let v = program_version();
    let program = system_program();
    server.publish(
        v,
        &zip(
            &[
                ("../fora.txt", b"x"),
                (r"..\fora.txt", b"x"),
                ("orbe.exe", &program),
            ],
            true,
        ),
    );
    let root = temp("caminhos");
    let folder = root.join("descargas");
    let package = fetch(&server, &folder).unwrap();
    assert!(package.texts.is_empty());
    assert!(!root.join("fora.txt").exists() && !folder.join("fora.txt").exists());
    drop(package);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn errors_offline_limits_and_cancelling() {
    // Uma porta fechada.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let closed = Endpoint::local(&format!("http://127.0.0.1:{port}/latest")).unwrap();
    assert!(matches!(check(&closed, OLD), Err(UpdateError::Offline(_))));

    let server = Server::start();
    server.route(
        "/latest",
        Reply {
            status: 403,
            ..ok(b"rate limit".to_vec())
        },
    );
    assert!(matches!(
        check(&server.endpoint(), OLD),
        Err(UpdateError::Server(403))
    ));
    server.route("/latest", ok(vec![b' '; (MAX_JSON + 1) as usize]));
    assert!(matches!(
        check(&server.endpoint(), OLD),
        Err(UpdateError::Size)
    ));

    let v = program_version();
    let bytes = good_zip();
    server.publish(v, &bytes);
    server.route(
        "/zip",
        Reply {
            slow: true,
            ..ok(bytes)
        },
    );
    let release = check(&server.endpoint(), OLD).unwrap().unwrap();
    let folder = temp("cancelar");
    let cancel = AtomicBool::new(false);
    let started = std::time::Instant::now();
    let e = download(&server.endpoint(), &release, OLD, &folder, &cancel, &|_| {
        cancel.store(true, Ordering::Relaxed);
    })
    .unwrap_err();
    assert!(matches!(e, UpdateError::Cancelled), "{e}");
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(folder);
}

fn installed(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp(name);
    let exe = dir.join("Meu Orbe ção.exe");
    std::fs::write(&exe, b"o programa anterior").unwrap();
    std::fs::write(dir.join("LICENSE"), b"de outra coisa").unwrap();
    std::fs::write(dir.join("LEIA-ME.txt"), b"Orbe antigo").unwrap();
    (dir, exe)
}

fn package_of(program: Vec<u8>) -> Package {
    Package {
        version: Version(9, 9, 9),
        program,
        texts: vec![
            ("LICENSE", b"nova".to_vec()),
            ("LEIA-ME.txt", b"Orbe novo".to_vec()),
        ],
        _folder: Folder::new(&scratch("pacote")).unwrap(),
    }
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

/// Como estava antes: o mesmo programa e nada a mais.
fn untouched(dir: &Path, exe: &Path) {
    assert_eq!(std::fs::read(exe).unwrap(), b"o programa anterior");
    assert_eq!(names(dir), ["LEIA-ME.txt", "LICENSE", "Meu Orbe ção.exe"]);
    assert_eq!(
        std::fs::read(dir.join("LEIA-ME.txt")).unwrap(),
        b"Orbe antigo"
    );
}

#[test]
fn a_new_program_that_does_not_start_is_rolled_back() {
    // O `whoami` corre e sai sem dar o sinal; o segundo nem e um programa.
    for (name, program) in [("sai", system_program()), ("lixo", b"MZ lixo".to_vec())] {
        let (dir, exe) = installed(name);
        let e = apply(package_of(program), &exe).unwrap_err();
        assert!(matches!(e, UpdateError::Start), "{e}");
        untouched(&dir, &exe);
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn a_locked_program_is_left_alone() {
    use std::os::windows::fs::OpenOptionsExt;
    let (dir, exe) = installed("preso");
    // Sem partilhar o apagar, o nome nao se pode mudar.
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&exe)
        .unwrap();
    let e = apply(package_of(system_program()), &exe).unwrap_err();
    assert!(matches!(e, UpdateError::Io(_)), "{e}");
    drop(held);
    untouched(&dir, &exe);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_read_only_folder_is_noticed_and_nothing_changes() {
    let (dir, exe) = installed("so-leitura");
    assert!(writable(&exe));
    let icacls = |args: &[&str]| {
        let done = std::process::Command::new("icacls")
            .arg(&dir)
            .args(args)
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        assert!(done.success());
    };
    // "Todos" deixam de poder criar ficheiros e pastas aqui.
    icacls(&["/deny", "*S-1-1-0:(WD,AD)"]);
    let was = writable(&exe);
    let result = apply(package_of(system_program()), &exe);
    icacls(&["/remove:d", "*S-1-1-0"]);
    assert!(!was);
    assert!(matches!(result, Err(UpdateError::Io(_))));
    untouched(&dir, &exe);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn leftovers_are_removed_and_nothing_else() {
    let (dir, exe) = installed("restos");
    let updates = dir.join("update");
    std::fs::create_dir_all(updates.join("orbe-up-0011")).unwrap();
    std::fs::write(updates.join("orbe-up-0011").join("download.zip"), b"x").unwrap();
    for leftover in [
        "Meu Orbe ção.exe.old",
        "Meu Orbe ção.exe.new",
        "LICENSE.orbe-new",
    ] {
        std::fs::write(dir.join(leftover), b"x").unwrap();
    }
    cleanup(&exe, &updates);
    untouched(&dir, &exe);
    std::fs::create_dir_all(updates.join("de-outra-coisa")).unwrap();
    cleanup(&exe, &updates);
    assert!(updates.join("de-outra-coisa").exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn texts_are_refreshed_only_in_a_folder_that_is_proved_to_be_orbes() {
    const OURS: &str = "Orbe\nCodigo: https://github.com/joaovitorxn/orbe\n";
    let texts = |readme: &str| -> Vec<(&str, Vec<u8>)> {
        vec![
            ("LICENSE", b"GNU GENERAL PUBLIC LICENSE nova".to_vec()),
            ("THIRD-PARTY-LICENSES.txt", b"Orbe terceiros novos".to_vec()),
            ("LEIA-ME.txt", readme.as_bytes().to_vec()),
        ]
    };
    let new = format!("{OURS}novo");
    // Sem o LEIA-ME do Orbe ao lado, nada muda: nem um LICENSE GPL alheio, nem um
    // ficheiro de terceiros que fala do Orbe.
    for readme in [None, Some("Outro programa. Orbe.")] {
        let dir = temp("textos-alheios");
        let theirs = [
            ("LICENSE", "GNU GENERAL PUBLIC LICENSE de outro"),
            ("THIRD-PARTY-LICENSES.txt", "Orbe e outros"),
        ];
        for (name, data) in theirs {
            std::fs::write(dir.join(name), data).unwrap();
        }
        if let Some(r) = readme {
            std::fs::write(dir.join("LEIA-ME.txt"), r).unwrap();
        }
        super::install::refresh_texts(&dir, &texts(&new));
        for (name, data) in theirs {
            assert_eq!(std::fs::read_to_string(dir.join(name)).unwrap(), data);
        }
        if let Some(r) = readme {
            assert_eq!(std::fs::read_to_string(dir.join("LEIA-ME.txt")).unwrap(), r);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
    // Numa pasta do Orbe mudam os tres; o que nao estava nao aparece.
    let dir = temp("textos-nossos");
    std::fs::write(dir.join("LEIA-ME.txt"), OURS).unwrap();
    std::fs::write(dir.join("LICENSE"), "GNU GENERAL PUBLIC LICENSE").unwrap();
    super::install::refresh_texts(&dir, &texts(&new));
    assert_eq!(
        std::fs::read_to_string(dir.join("LEIA-ME.txt")).unwrap(),
        new
    );
    assert!(
        std::fs::read_to_string(dir.join("LICENSE"))
            .unwrap()
            .ends_with("nova")
    );
    assert_eq!(names(&dir), ["LEIA-ME.txt", "LICENSE"]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_failed_start_gives_back_a_database_the_newer_version_had_changed() {
    let (dir, exe) = installed("base");
    let db = dir.join("orbe.db");
    let store = crate::Store::open(&db).unwrap();
    store.set_setting("name", "Ana").unwrap();
    drop(store);
    let backups = dir.join("update");
    let pending = swap_in(package_of(system_program()), &exe)
        .unwrap()
        .start(&[], Some(&db), &backups)
        .unwrap();
    // O que o novo faria antes de falhar.
    let store = crate::Store::open(&db).unwrap();
    store.set_setting("name", "do novo").unwrap();
    store.pretend_newer_schema().unwrap();
    drop(store);
    assert!(crate::Store::open(&db).is_err());
    let failed = pending.wait(Duration::from_secs(30)).unwrap_err();
    assert!(failed.restored);
    let store = crate::Store::open(&db).unwrap();
    assert_eq!(store.setting("name").unwrap().as_deref(), Some("Ana"));
    drop(store);
    assert_eq!(std::fs::read(&exe).unwrap(), b"o programa anterior");
    assert!(!backups.exists());
    let _ = std::fs::remove_dir_all(dir);
}

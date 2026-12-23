//! De ponta a ponta com o `orbe.exe` verdadeiro: procurar, descarregar, conferir,
//! trocar um programa em uso e arrancar o novo, que confirma, sai ou fica parado.
//! O servidor e local. So o caso que confirma abre janela (no segundo monitor, sem
//! som nem foco) e por isso pede-se a parte:
//! `cargo test -p orbe-app --test update -- --ignored`.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use orbe_core::Store;
use orbe_core::update::{self, Endpoint, Swapped, Version};

/// Um zip sem compressao, com o CRC de cada entrada.
fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let crc = |data: &[u8]| {
        !data.iter().fold(!0u32, |mut c, &b| {
            c ^= u32::from(b);
            for _ in 0..8 {
                c = (c >> 1) ^ (0xedb8_8320 & (c & 1).wrapping_neg());
            }
            c
        })
    };
    let (mut out, mut central) = (Vec::new(), Vec::new());
    for (name, data) in entries {
        let at = out.len() as u32;
        let mut shared = Vec::new();
        for v in [20u16, 0, 0, 0, 0] {
            shared.extend(v.to_le_bytes());
        }
        for v in [crc(data), data.len() as u32, data.len() as u32] {
            shared.extend(v.to_le_bytes());
        }
        shared.extend((name.len() as u32).to_le_bytes());
        out.extend(b"PK\x03\x04");
        out.extend(&shared);
        out.extend(name.as_bytes());
        out.extend(*data);
        central.extend(b"PK\x01\x02\x14\0");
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
    out.extend([0; 2]);
    out
}

fn sha256(file: &Path) -> String {
    let out = Command::new("certutil")
        .arg("-hashfile")
        .arg(file)
        .arg("SHA256")
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.replace(' ', ""))
        .find(|l| l.len() == 64 && l.bytes().all(|b| b.is_ascii_hexdigit()))
        .expect("certutil")
}

fn serve(version: &str, package: Vec<u8>, digest: String) -> Endpoint {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let release = format!(
        r#"{{"tag_name":"v{version}","assets":[{{"name":"orbe-{version}-windows-x64.zip","size":{},"digest":"sha256:{digest}","browser_download_url":"{base}/zip"}}]}}"#,
        package.len()
    );
    let endpoint = Endpoint::local(&format!("{base}/latest")).unwrap();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut first = String::new();
            let _ = reader.read_line(&mut first);
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 0) && line != "\r\n" {
                line.clear();
            }
            let body: &[u8] = if first.contains("/latest") {
                release.as_bytes()
            } else {
                &package
            };
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(body);
        }
    });
    endpoint
}

struct Kill(Child);

impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

const OURS: &[u8] = b"Orbe novo - https://github.com/joaovitorxn/orbe";
const OLD_TEXT: &[u8] = b"Orbe antigo - https://github.com/joaovitorxn/orbe";

/// Uma instalacao "anterior": o mesmo programa com um rabo a mais, noutro nome,
/// com uma base de dados e os textos.
struct Installed {
    root: PathBuf,
    exe: PathBuf,
    old: Vec<u8>,
    program: Vec<u8>,
}

impl Installed {
    fn new(name: &str) -> Installed {
        let root = std::env::temp_dir().join(format!(
            "orbe-e2e-{}-{name} pasta com espaço ção",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let program = std::fs::read(env!("CARGO_BIN_EXE_orbe")).unwrap();
        let exe = root.join("Meu Orbe.exe");
        let mut old = program.clone();
        old.extend(b"anterior");
        std::fs::write(&exe, &old).unwrap();
        std::fs::write(root.join("LEIA-ME.txt"), OLD_TEXT).unwrap();
        let store = Store::open(&root.join("orbe.db")).unwrap();
        store.set_setting("name", "Ana").unwrap();
        Installed {
            root,
            exe,
            old,
            program,
        }
    }

    fn database(&self) -> PathBuf {
        self.root.join("orbe.db")
    }

    fn args(&self, how: Option<&str>) -> Vec<OsString> {
        let name = format!("Orbe.Teste.e2e.{}", std::process::id());
        let mut all: Vec<OsString> = ["--demo", "--mudo", "--monitor", "secondary", "--instance"]
            .map(OsString::from)
            .to_vec();
        all.push(name.into());
        all.push("--db".into());
        all.push(self.database().into());
        if let Some(how) = how {
            all.push("--update-test".into());
            all.push(how.into());
        }
        all
    }

    /// Descarrega a versao deste teste e poe-na no lugar do programa.
    fn swap(&self) -> Swapped {
        let version = env!("CARGO_PKG_VERSION");
        let package = zip(&[("LEIA-ME.txt", OURS), ("orbe.exe", &self.program)]);
        std::fs::write(self.root.join("pacote.zip"), &package).unwrap();
        let digest = sha256(&self.root.join("pacote.zip"));
        std::fs::remove_file(self.root.join("pacote.zip")).unwrap();
        let endpoint = serve(version, package, digest);
        let current = Version(0, 0, 1);
        let release = update::check(&endpoint, current)
            .unwrap()
            .expect("versao nova");
        assert_eq!(release.version.to_string(), version);
        let package = update::download(
            &endpoint,
            &release,
            current,
            &self.root.join("update"),
            &AtomicBool::new(false),
            &|_| {},
        )
        .unwrap();
        assert!(update::writable(&self.exe));
        update::swap_in(package, &self.exe).unwrap()
    }

    /// Ficou tudo como antes, e o anterior abre a base de dados.
    fn as_before(&self) {
        assert_eq!(std::fs::read(&self.exe).unwrap(), self.old);
        assert!(!self.root.join("Meu Orbe.exe.old").exists());
        // Um programa a correr nao se apaga: o novo ja saiu.
        assert!(!self.root.join("Meu Orbe.exe.new").exists());
        assert_eq!(
            std::fs::read(self.root.join("LEIA-ME.txt")).unwrap(),
            OLD_TEXT
        );
        let store = Store::open(&self.database()).expect("base de dados");
        assert_eq!(store.setting("name").unwrap().as_deref(), Some("Ana"));
    }
}

impl Drop for Installed {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn a_new_program_that_exits_or_hangs_is_undone() {
    // Sai logo: sabe-se sem esperar o prazo todo.
    let it = Installed::new("sai");
    let started = Instant::now();
    let pending = it
        .swap()
        .start(
            &it.args(Some("crash")),
            Some(&it.database()),
            &it.root.join("update"),
        )
        .unwrap();
    let failed = pending.wait(Duration::from_secs(120)).unwrap_err();
    assert!(failed.restored);
    assert!(started.elapsed() < Duration::from_secs(60));
    it.as_before();

    // Fica parado: passado o prazo, e morto.
    let it = Installed::new("parado");
    let pending = it
        .swap()
        .start(
            &it.args(Some("hang")),
            Some(&it.database()),
            &it.root.join("update"),
        )
        .unwrap();
    let failed = pending.wait(Duration::from_secs(8)).unwrap_err();
    assert!(failed.restored);
    it.as_before();
}

#[test]
#[ignore = "abre uma janela no segundo monitor"]
fn a_new_program_that_opens_confirms_and_keeps_the_data() {
    let it = Installed::new("abre");
    // O anterior a correr, parado e sem janela: e o programa "em uso" que se troca.
    let running = Kill(
        Command::new(&it.exe)
            .args(it.args(Some("hold")))
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let pending = it
        .swap()
        .start(
            &it.args(None),
            Some(&it.database()),
            &it.root.join("update"),
        )
        .unwrap();
    let mut new = Kill(pending.wait(update::START_TIME).expect("confirmacao"));
    assert!(matches!(new.0.try_wait(), Ok(None)), "o novo saiu");
    assert_eq!(std::fs::read(&it.exe).unwrap(), it.program);
    assert_eq!(
        std::fs::read(it.root.join("Meu Orbe.exe.old")).unwrap(),
        it.old
    );
    assert_eq!(std::fs::read(it.root.join("LEIA-ME.txt")).unwrap(), OURS);
    drop((running, new));
    let store = Store::open(&it.database()).unwrap();
    assert_eq!(store.setting("name").unwrap().as_deref(), Some("Ana"));
    drop(store);
    update::cleanup(&it.exe, &it.root.join("update"));
    assert!(!it.root.join("Meu Orbe.exe.old").exists());
    assert!(!it.root.join("update").exists());
}

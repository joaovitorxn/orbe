//! Entrada roteirizada para testes (so em debug ou com a funcionalidade `script`).
//! Uma ordem por linha; as coordenadas sao em unidades do palco.
//!
//! wait MS | key NOME [shift|ctrl] | type TEXTO | pad DIRECAO-OU-BOTAO | hover X Y | click X Y
//! down X Y | drag X Y | up | wheel X Y DY | system dark|light | where
//! set CHAVE VALOR |
//! strip PREFIXO N MS | slowscan MS | scroll DY | cursorinfo FICHEIRO | size W H (pixeis fisicos) | shot FICHEIRO | report FICHEIRO | blur | minimize | close | tray open|quit
//! startup FICHEIRO | state | focus CHAVE | quit

use std::path::PathBuf;
use std::time::Duration;

use gpui::{Context, Window, px, size};

use crate::app::App;
use crate::form::Picker;
use crate::input::Moved;
use crate::nav::Dir;
use crate::oscursor;
use crate::pad::{PadEvent, PadInfo, PadKind, PadMsg};
use crate::settings::Settings;
use crate::sys;
use crate::tray;

fn pad(name: &str) -> Option<PadEvent> {
    Some(match name {
        "up" => PadEvent::Move(Dir::Up),
        "down" => PadEvent::Move(Dir::Down),
        "left" => PadEvent::Move(Dir::Left),
        "right" => PadEvent::Move(Dir::Right),
        "confirm" => PadEvent::Confirm,
        "back" => PadEvent::Back,
        "details" => PadEvent::Details,
        "search" => PadEvent::Search,
        "prev" => PadEvent::Prev,
        "next" => PadEvent::Next,
        "ltab" => PadEvent::PrevTab,
        "rtab" => PadEvent::NextTab,
        "start" => PadEvent::Start,
        _ => return None,
    })
}

fn report(app: &App, path: &str) {
    let mut gaps = app.frame_times.take_gaps();
    gaps.sort_by(f32::total_cmp);
    let mut times = app.frame_times.take();
    times.sort_by(f32::total_cmp);
    let n = times.len();
    let text = if n == 0 {
        "frames 0\n".to_string()
    } else {
        format!(
            "frames {n}\nmean_ms {:.2}\nmedian_ms {:.2}\np95_ms {:.2}\nmax_ms {:.2}\n",
            times.iter().sum::<f32>() / n as f32,
            times[n / 2],
            times[n * 95 / 100],
            times[n - 1]
        )
    };
    let g = gaps.len();
    let text = if g == 0 {
        text
    } else {
        format!(
            "{text}gaps {g}\ngap_median_ms {:.2}\ngap_p95_ms {:.2}\ngap_max_ms {:.2}\n",
            gaps[g / 2],
            gaps[g * 95 / 100],
            gaps[g - 1]
        )
    };
    if let Err(e) = std::fs::write(path, text) {
        eprintln!("{path}: {e}");
    }
}

fn step(app: &mut App, line: &str, window: &mut Window, cx: &mut Context<App>) {
    let (command, rest) = line.split_once(' ').unwrap_or((line, ""));
    let mut args = rest.split_whitespace();
    let mut number = || {
        args.next()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.0)
    };
    match command {
        "key" => {
            let mut parts = rest.split_whitespace();
            let key = parts.next().unwrap_or("");
            let modifier = parts.next();
            let shift = modifier == Some("shift");
            let used = if modifier == Some("ctrl") {
                app.key_ctrl(key)
            } else {
                app.key(key, shift, false, window, cx)
            };
            if !used {
                eprintln!("tecla sem efeito: {key}");
            }
        }
        "type" => app.type_text(rest),
        // A resposta a proxima "Procurar…": `pick CAMINHO` ou `pick cancel`.
        "pick" => {
            if let Picker::Scripted(answers) = &mut app.picker {
                answers.push_back((rest != "cancel").then(|| PathBuf::from(rest)));
            }
        }
        // Ficheiro largado sobre a janela.
        "drop" => app.dropped(&[PathBuf::from(rest)]),
        "form" => match &app.form {
            Some(f) => println!(
                "caminho={:?} nome={:?} args={:?} capa={:?} erro={:?} foco={}",
                f.path,
                f.name,
                f.args,
                f.cover,
                f.error.as_ref().map(|e| e.text()),
                app.focus
            ),
            None => println!("sem janela de juntar foco={}", app.focus),
        },
        // Simula um controle ligado: `controller ps|xbox NOME` ou `controller none`.
        "controller" => {
            let info = rest.split_once(' ').map(|(kind, name)| PadInfo {
                name: name.to_string(),
                kind: if kind == "ps" {
                    PadKind::PlayStation
                } else {
                    PadKind::Xbox
                },
            });
            app.pad(PadMsg::Device(info), window, cx);
        }
        "pad" => match pad(rest) {
            Some(e) => app.pad(PadMsg::Input(e), window, cx),
            None => eprintln!("comando desconhecido: {rest}"),
        },
        // Um movimento do rato simulado (o verdadeiro nao e mexido).
        "hover" => {
            let (x, y) = (number(), number());
            let k = crate::view::scale(window, app.settings.scale);
            let at = ((x * k) as i32, (y * k) as i32);
            if app.mouse_moved(at) != Moved::Ignore {
                app.hover(x, y);
            }
        }
        "click" => {
            let (x, y) = (number(), number());
            app.click(x, y, window, cx);
            oscursor::release();
            app.release();
        }
        "down" => {
            let (x, y) = (number(), number());
            app.click(x, y, window, cx);
        }
        "drag" => {
            let (x, y) = (number(), number());
            if !app.drag_to(x, y) {
                app.hover(x, y);
            }
        }
        "up" => {
            oscursor::release();
            app.release();
        }
        "wheel" => {
            let (x, y, dy) = (number(), number(), number());
            app.wheel_at(x, y, -dy);
        }
        "system" => app.set_system_dark(rest == "dark"),
        // Um ajuste direto, pela chave guardada: `set tint lagoa`.
        "set" => {
            if let Some((key, value)) = rest.split_once(' ') {
                app.persist.set_setting(key, value);
                app.settings = Settings::load(|k| app.persist.setting(k));
                app.apply_language();
                app.reveal_pending = true;
                app.apply_sound();
            }
        }
        // Finge outro idioma do Windows (o Windows fica como esta).
        "locale" => {
            crate::i18n::inject_system(rest);
            app.apply_language();
        }
        // Como um IME: `compose TEXTO` marca, `commit TEXTO` confirma.
        "compose" => app.compose_text(rest),
        "commit" => app.commit_text(rest),
        // Onde ficou o alvo com o foco e a calha dele.
        "where" => match app.focused_hit() {
            Some(h) => println!("alvo={} r={:?} calha={:?}", h.key, h.r, h.track),
            None => println!("sem alvo"),
        },
        "scroll" => app.wheel(-number()),
        // O HCURSOR criado, lido de volta para `FICHEIRO`.
        "cursorinfo" => match app.hwnd {
            Some(hwnd) => println!("modo={:?} {}", app.mode(), oscursor::probe(hwnd, rest)),
            None => println!("sem janela"),
        },
        "size" => {
            let (w, h) = (number(), number());
            let f = window.scale_factor();
            window.resize(size(px(w / f), px(h / f)));
        }
        "report" => report(app, rest),
        "focus" => {
            app.set_focus(rest);
            app.reveal();
        }
        "state" => println!(
            "modo_entrada={:?} visivel={} foco={} ecra={:?} vista={:?} jogos={} launchers={} escala={} rolagem={} musica={} sons={} analogico={} tema={} modo={}",
            app.mode(),
            app.visible,
            app.focus,
            app.screen,
            app.view,
            app.entries.len(),
            app.found_launchers().len(),
            app.settings.scale,
            app.scroll.round(),
            app.settings.music_volume,
            app.settings.sfx_volume,
            app.settings.sensitivity,
            app.settings.tint.id(),
            app.settings.mode.id()
        ),
        "hub" => println!(
            "seccao={} passo={:?} teclado_no_ecra={} texto={:?} filtro={:?} aba={} nome={:?} avatar={} ocultos={:?}",
            app.hub().label(),
            app.setup.as_ref().map(|s| s.step),
            app.osk.is_some(),
            app.input,
            app.filter,
            app.section.label(),
            app.settings.name,
            app.settings.avatar.id(),
            app.settings.off
        ),
        // A configuracao inicial num PC sem launchers.
        "nolaunchers" => {
            if let Some(lib) = app.setup.as_mut().and_then(|s| s.library.as_mut()) {
                lib.games.clear();
                lib.launchers.iter_mut().for_each(|l| l.installed = false);
            }
        }
        // Simula a janela sem foco (nada deve mexer).
        "blur" => {
            app.forced_active = false;
            oscursor::force(false);
            app.active = false;
        }
        "minimize" => window.minimize_window(),
        // O X, o Alt+F4 e o "Fechar" do menu acabam todos neste pedido.
        "close" => {
            if app.close_requested(window, cx) {
                cx.quit();
            }
        }
        "tray" => match app.hwnd {
            Some(hwnd) if rest == "open" => tray::pretend(hwnd, false),
            Some(hwnd) if rest == "quit" => tray::pretend(hwnd, true),
            _ => println!("bandeja={} visivel={}", tray::hidden(), app.visible),
        },
        "startup" => {
            if let Err(e) = std::fs::write(
                rest,
                format!("first_frame_ms {:.0}\n", app.frame_times.first_frame()),
            ) {
                eprintln!("{rest}: {e}");
            }
        }
        "images" => println!("imagens (prontas, falhadas)={:?}", app.images.counts()),
        // Uma procura demorada: os launchers chegam um a um e a resposta depois.
        "slowscan" => app.slow_scan = rest.parse().unwrap_or(0),
        "quit" => cx.quit(),
        _ => eprintln!("ordem desconhecida: {line}"),
    }
    cx.notify();
}

pub fn run(path: PathBuf, window: &mut Window, cx: &mut Context<App>) {
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{}: {e}", path.display());
            return;
        }
    };
    cx.spawn_in(window, async move |this, cx| {
        for line in text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            if let Some(ms) = line.strip_prefix("wait ") {
                let ms = ms.parse().unwrap_or(0);
                cx.background_executor()
                    .timer(Duration::from_millis(ms))
                    .await;
            } else if let Some(rest) = line.strip_prefix("strip ") {
                // `strip PREFIXO N MS`: N capturas espacadas, enquanto o roteiro segue.
                let mut a = rest.split_whitespace();
                let prefix = a.next().unwrap_or("strip").to_string();
                let n: usize = a.next().and_then(|v| v.parse().ok()).unwrap_or(8);
                let gap: u64 = a.next().and_then(|v| v.parse().ok()).unwrap_or(50);
                let Ok(Some(handle)) = this.update_in(cx, |_, window, _| sys::hwnd(window)) else {
                    break;
                };
                cx.background_executor()
                    .spawn(async move {
                        let start = std::time::Instant::now();
                        let mut shots = Vec::new();
                        for i in 0..n {
                            let due = Duration::from_millis(gap * i as u64);
                            if let Some(wait) = due.checked_sub(start.elapsed()) {
                                std::thread::sleep(wait);
                            }
                            let at = start.elapsed().as_millis();
                            shots.push((at, sys::capture(handle)));
                        }
                        for (i, (at, img)) in shots.into_iter().enumerate() {
                            let file = format!("{prefix}_{i}_{at}.png");
                            match img {
                                Some(img) => {
                                    if let Err(e) = img.save(&file) {
                                        eprintln!("{file}: {e}");
                                    }
                                }
                                None => eprintln!("captura falhou: {file}"),
                            }
                        }
                    })
                    .detach();
            } else if let Some(file) = line.strip_prefix("shot ") {
                let Ok(Some(handle)) = this.update_in(cx, |_, window, _| sys::hwnd(window)) else {
                    break;
                };
                let file = file.to_string();
                cx.background_executor()
                    .spawn(async move {
                        match sys::capture(handle) {
                            Some(img) => {
                                if let Err(e) = img.save(&file) {
                                    eprintln!("{file}: {e}");
                                }
                            }
                            None => eprintln!("captura falhou: {file}"),
                        }
                    })
                    .await;
            } else if this
                .update_in(cx, |app, window, cx| step(app, line, window, cx))
                .is_err()
            {
                break;
            }
        }
        // Um roteiro nunca deixa a janela presa na bandeja.
        let _ = this.update(cx, |app, _| {
            if let Some(hwnd) = app.hwnd {
                tray::show_quietly(hwnd);
            }
        });
    })
    .detach();
}

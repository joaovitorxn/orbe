//! Lista o que o nucleo encontra neste computador. So le.
use std::time::Instant;

use orbe_core::LaunchTarget;

fn main() {
    let start = Instant::now();
    let library = orbe_core::scan();
    let elapsed = start.elapsed();

    for info in &library.launchers {
        let count = library
            .games
            .iter()
            .filter(|g| g.launcher == info.id)
            .count();
        println!(
            "{}: instalado={} jogos={} problemas={:?}",
            info.id.name(),
            info.installed,
            count,
            info.problems
        );
    }
    println!();
    for game in &library.games {
        let art: String = [
            ("larga", &game.art.wide),
            ("fundo", &game.art.hero),
            ("icone", &game.art.icon),
        ]
        .iter()
        .map(|(label, path)| format!("{label}={} ", if path.is_some() { "s" } else { "n" }))
        .collect();
        let kind = match game.launch {
            LaunchTarget::Uri(_) => "uri",
            LaunchTarget::Aumid(_) => "aumid",
            LaunchTarget::Exe { .. } => "exe",
        };
        println!(
            "{:<10} | {:<40} | {:>8} | {:>7} min | {}| {kind}",
            game.launcher.name(),
            game.name,
            game.size_bytes.map_or_else(
                || "?".into(),
                |b| format!("{:.1} GB", b as f64 / 1_073_741_824.0)
            ),
            game.launcher_minutes
                .map_or_else(|| "?".into(), |m| m.to_string()),
            art,
        );
    }
    println!("\nLeitura em {elapsed:.2?}");
}

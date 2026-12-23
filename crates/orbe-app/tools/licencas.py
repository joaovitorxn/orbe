#!/usr/bin/env python3
"""Gera THIRD-PARTY-LICENSES.txt na raiz do projeto.

Usa `cargo metadata --offline` e os textos de licença que já estão no registo
local do cargo (compile o projeto uma vez antes). Uso:

    python crates/orbe-app/tools/licencas.py
"""
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
TARGET = "x86_64-pc-windows-msvc"
NAMES = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense)", re.I)
SKIP = {".rs", ".py", ".sh", ".toml", ".json"}


def texts(folder):
    found = []
    for entry in sorted(folder.iterdir()):
        if not NAMES.match(entry.name):
            continue
        files = sorted(entry.rglob("*")) if entry.is_dir() else [entry]
        found += [f for f in files if f.is_file() and f.suffix.lower() not in SKIP]
    return found


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--offline", "--format-version", "1",
         "--filter-platform", TARGET], cwd=ROOT))
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}

    def proc_macro(p):
        return any("proc-macro" in t["kind"] for t in p["targets"])

    # So o que entra no executavel: dependencias normais, sem macros de compilacao.
    seen, stack = set(), list(meta["workspace_members"])
    while stack:
        current = stack.pop()
        if current in seen:
            continue
        seen.add(current)
        for dep in nodes[current]["deps"]:
            if any(k["kind"] is None for k in dep["dep_kinds"]) \
                    and not proc_macro(packages[dep["pkg"]]):
                stack.append(dep["pkg"])
    used = sorted((packages[i] for i in seen - set(meta["workspace_members"])),
                  key=lambda p: (p["name"], p["version"]))

    blocks, without_licence, without_text, copyleft = {}, [], [], []
    rows = []
    for p in used:
        name = f"{p['name']} {p['version']}"
        licence = p.get("license") or (
            f"ver ficheiro {p['license_file']}" if p.get("license_file") else None)
        if not licence:
            without_licence.append(name)
        # So conta se nao houver alternativa permissiva no "OR".
        elif all(re.search(r"\b(A|L)?GPL", part) for part in re.split(r"\bOR\b|/", licence)):
            copyleft.append(f"{name}: {licence}")
        rows.append(f"{name}\n  licença: {licence or 'NÃO DECLARADA'}\n"
                    f"  repositório: {p.get('repository') or 'não indicado'}")
        folder = Path(p["manifest_path"]).parent
        files = texts(folder)
        if p.get("license_file"):
            extra = (folder / p["license_file"]).resolve()
            if extra.is_file() and extra not in files:
                files.append(extra)
        if not files:
            without_text.append(f"{name} ({licence})")
        for f in files:
            body = f.read_text("utf-8", errors="replace").replace("\r\n", "\n").strip()
            key = hashlib.sha256(" ".join(body.split()).encode()).hexdigest()
            blocks.setdefault(key, (body, []))[1].append(f"{name} ({f.name})")

    # O Symphonia (MPL-2.0) nao traz o texto: usa o de outro pacote do registo.
    if any("MPL-2.0" in (p.get("license") or "") for p in used) and not any(
            "Mozilla Public License Version 2.0" in b[0] for b in blocks.values()):
        registry = Path(used[0]["manifest_path"]).parents[1]
        for f in sorted(registry.glob("*/LICENSE*")):
            body = f.read_text("utf-8", errors="replace").replace("\r\n", "\n").strip()
            if body.startswith("Mozilla Public License Version 2.0"):
                blocks["mpl"] = (body, ["pacotes sob MPL-2.0 (código-fonte nos repositórios acima)"])
                break
        else:
            sys.exit("texto da MPL-2.0 não encontrado no registo do cargo")

    bar = "=" * 78
    out = ["Licenças de terceiros incluídos no Orbe", bar, "",
           f"Bibliotecas Rust ligadas em orbe.exe ({TARGET}): {len(used)}.",
           "Gerado por crates/orbe-app/tools/licencas.py.", "",
           "Também incluídos:",
           "- Fonte M PLUS Rounded 1c, SIL Open Font License 1.1 (texto abaixo).",
           "- Formas de ícones do Simple Icons (https://simpleicons.org), CC0 1.0.",
           "- SQLite (compilado por libsqlite3-sys), domínio público.",
           "- Biblioteca padrão do Rust, MIT OU Apache-2.0.",
           "Os nomes e as marcas pertencem aos respetivos donos.", ""]
    out += [bar, "Bibliotecas", bar, ""] + rows
    if without_text:
        out += ["", "Pacotes publicados sem ficheiro de licença (vale a licença declarada",
                "acima; os textos das licenças padrão estão mais abaixo):", ""]
        out += [f"- {n}" for n in without_text]
    ofl = (ROOT / "crates/orbe-app/assets/fonts/OFL.txt").read_text("utf-8").replace("\r\n", "\n")
    out += ["", bar, "M PLUS Rounded 1c (SIL Open Font License 1.1)", bar, "", ofl.strip()]
    out += ["", bar, "Textos de licença", bar]
    for body, owners in sorted(blocks.values(), key=lambda b: b[1][0]):
        out += ["", "-" * 78, "Aplica-se a: " + "; ".join(owners), "-" * 78, "", body]
    (ROOT / "THIRD-PARTY-LICENSES.txt").write_text(
        "\n".join(out) + "\n", "utf-8", newline="\n")

    print(f"pacotes: {len(used)}, textos: {len(blocks)}")
    for title, items in (("sem licença", without_licence), ("GPL/LGPL/AGPL", copyleft),
                         ("sem texto", without_text)):
        print(f"{title}: {items}")
    return 1 if without_licence or copyleft else 0


if __name__ == "__main__":
    sys.exit(main())

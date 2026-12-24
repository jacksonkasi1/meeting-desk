#!/usr/bin/env python3
"""Writes THIRD_PARTY_NOTICES.md from the locked Rust, JavaScript and Swift
dependencies. Needs no network once the packages are fetched. Fails if a
package has no licence, or one that is not on the accepted list."""
import json, pathlib, re, subprocess, sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = "aarch64-apple-darwin"

# Licences that allow use in a proprietary app. MPL-2.0 covers only the
# package's own files, whose source must stay available. Anything else,
# including GPL, LGPL and AGPL, needs a decision by a person.
ACCEPTED = {
    "0BSD", "Apache-2.0", "BSD-2-Clause", "BSD-3-Clause", "BSL-1.0", "CC0-1.0", "CDLA-Permissive-2.0",
    "ISC", "MIT", "MIT-0", "MPL-2.0", "Unicode-3.0", "Unlicense", "WTFPL", "Zlib",
    "blessing",  # SQLite's public domain notice
    "bzip2-1.0.6",
}
REFUSED_TEXT = re.compile(r"^\s*GNU (LESSER |AFFERO |LIBRARY )?GENERAL PUBLIC LICENSE", re.M)
LICENCE_FILE = re.compile(r"(UN)?LICEN[CS]E|NOTICE|COPYING|COPYRIGHT|THIRD.?PARTY", re.I)
CODE = {".rs", ".py", ".js", ".ts", ".c", ".h", ".json", ".toml"}
# FluidAudio still carries the licence texts of a speech synthesiser it no
# longer contains. `strings md-worker-fluid` shows nothing of eSpeak NG.
LEFT_OVER = {"espeak-ng"}
# Not part of what is built.
SKIPPED = {"tests", "test", "examples", "benches", "docs", "node_modules", "target", ".git"}

MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""


def run(*args):
    done = subprocess.run(args, cwd=ROOT, capture_output=True, text=True)
    if done.returncode:
        sys.exit(f"{' '.join(args)} failed:\n{done.stderr}{done.stdout}")
    return done.stdout


def linked():
    """Names and versions that Cargo links. The metadata below also lists what
    only the build tools' own features ask for, such as zstd for zip."""
    tree = run("cargo", "tree", "--workspace", "--locked", "--offline", "--target", TARGET,
               "--edges", "normal", "--prefix", "none", "--format", "{p}")
    return {tuple(line.split()[:2]) for line in tree.splitlines() if line}


def rust():
    """Everything linked into the app or a worker: normal dependencies of the
    workspace, plus source packages that a build script compiles in."""
    meta = json.loads(run("cargo", "metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform", TARGET))
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    in_app = linked()
    seen, waiting = set(), list(meta["workspace_members"])
    while waiting:
        node = waiting.pop()
        if node in seen:
            continue
        seen.add(node)
        for dep in nodes[node]["deps"]:
            kinds = {k["kind"] for k in dep["dep_kinds"]}
            package = packages[dep["pkg"]]
            normal = None in kinds and (package["name"], f"v{package['version']}") in in_app
            if normal or ("build" in kinds and package["name"].endswith("-src")):
                waiting.append(dep["pkg"])
    for p in (packages[i] for i in seen):
        if p["source"]:
            yield {
                "name": p["name"], "version": p["version"], "licence": p["license"] or "",
                "folder": pathlib.Path(p["manifest_path"]).parent, "authors": p["authors"],
                "repository": p["repository"], "url": f"https://crates.io/crates/{p['name']}/{p['version']}",
            }


def javascript():
    listed = json.loads(run("pnpm", "licenses", "list", "--prod", "--json"))
    for licence, packages in listed.items():
        for p in packages:
            for version, path in zip(p["versions"], p["paths"]):
                yield npm(p["name"], version, licence, pathlib.Path(path))
    # A build tool, but its base styles are copied into the stylesheet.
    folder = ROOT / "node_modules/tailwindcss"
    meta = json.loads((folder / "package.json").read_text())
    yield npm(meta["name"], meta["version"], meta["license"], folder)


def npm(name, version, licence, folder):
    return {
        "name": name, "version": version, "licence": licence, "folder": folder, "authors": [],
        "repository": None, "url": f"https://www.npmjs.com/package/{name}/v/{version}",
    }


# Swift packages do not declare a licence, so it is read here by a person.
SWIFT = {
    "eventsource": "MIT", "fluidaudio": "Apache-2.0 AND MIT AND BSD-2-Clause", "swift-asn1": "Apache-2.0",
    "swift-collections": "Apache-2.0", "swift-crypto": "Apache-2.0", "swift-huggingface": "Apache-2.0",
    "swift-jinja": "Apache-2.0", "swift-transformers": "Apache-2.0", "yyjson": "MIT",
}


def swift():
    """The packages of native/fluid, as fetched by its build."""
    pins = json.loads((ROOT / "native/fluid/Package.resolved").read_text())["pins"]
    for pin in pins:
        state, url = pin["state"], pin["location"]
        folder = ROOT / "target/fluid/checkouts" / pathlib.PurePosixPath(url).stem
        if not folder.is_dir():
            sys.exit(f"{pin['identity']} is not there. Run scripts/build-app.sh first.")
        yield {
            "name": pin["identity"], "version": state.get("version") or state["revision"][:12],
            "licence": SWIFT.get(pin["identity"], ""), "folder": folder, "authors": [],
            "repository": None, "url": url,
        }


def texts(folder):
    """Licence files at any depth, because native code is vendored in subfolders."""
    found = []
    for f in sorted(folder.iterdir()):
        if f.is_dir():
            if f.name not in SKIPPED | LEFT_OVER and not f.is_symlink():
                found += texts(f)
        elif LICENCE_FILE.match(f.name) and f.suffix not in CODE:
            found.append(f.read_text(errors="replace").strip())
    return [t for t in found if t]


def accepted(licence):
    """Evaluates an SPDX expression: AND needs every part, OR needs one."""
    tokens = re.findall(r"[()]|[^\s()/]+|/", licence)
    if not tokens:
        return False

    def either():
        ok = both()
        while tokens and tokens[0] in ("OR", "/"):
            tokens.pop(0)
            ok = both() or ok
        return ok

    def both():
        ok = one()
        while tokens and tokens[0] == "AND":
            tokens.pop(0)
            ok = one() and ok
        return ok

    def one():
        token = tokens.pop(0) if tokens else ""
        if token == "(":
            ok = either()
            if tokens:
                tokens.pop(0)
            return ok
        ok = token in ACCEPTED
        if tokens and tokens[0] == "WITH":
            # An exception only adds permissions.
            del tokens[:2]
        return ok

    return either() and not tokens


def substitute(package, others):
    """A text for a package published without its licence file."""
    for other in others:
        if other["repository"] and other["repository"] == package["repository"] and other["texts"]:
            return other["texts"]
    ids = re.findall(r"[^\s()/]+", package["licence"])
    if "MIT" in ids:
        people = ", ".join(re.sub(r"\s*<.*?>", "", a) for a in package["authors"]) or f"the {package['name']} authors"
        return [f"MIT License\n\nCopyright (c) {people}\n\n{MIT}"]
    for other in others:
        if other["licence"] == package["licence"] and len(other["texts"]) == 1:
            return other["texts"]
    return []


def main():
    packages = sorted([*rust(), *javascript(), *swift()], key=lambda p: (p["name"].lower(), p["version"]))
    for p in packages:
        p["texts"] = texts(p["folder"])
    problems = [f"{p['name']} {p['version']}: {p['licence'] or 'no licence'}" for p in packages if not accepted(p["licence"])]
    problems += [f"{p['name']} {p['version']}: contains a GPL text" for p in packages if any(REFUSED_TEXT.search(t) for t in p["texts"])]
    published = [p for p in packages if p["texts"]]
    missing = [p for p in packages if not p["texts"]]
    for p in missing:
        p["texts"] = substitute(p, published)
    problems += [f"{p['name']} {p['version']}: no licence text found" for p in packages if not p["texts"]]
    if problems:
        sys.exit("These need a decision:\n" + "\n".join(problems))

    silero = (ROOT / "crates/inference/assets/silero-vad-LICENSE.txt").read_text().strip()
    # Copies that differ only in line breaks are printed once.
    users = {" ".join(silero.split()): (silero, ["Silero VAD model"])}
    # Libraries inside the prebuilt sherpa-onnx archive, which has no licence files.
    for file in sorted((ROOT / "scripts/licences").glob("*.txt")):
        body = file.read_text(encoding="utf-8-sig").strip()
        users.setdefault(" ".join(body.split()), (body, []))[1].append(file.stem)
    for p in packages:
        for body in dict.fromkeys(p["texts"]):
            names = users.setdefault(" ".join(body.split()), (body, []))[1]
            names.append(f"{p['name']} {p['version']}")

    rows = [f"| {p['name']} | {p['version']} | {p['licence']} |" for p in packages]
    source = [f"- {p['name']} {p['version']}: <{p['url']}>" for p in packages if "MPL-2.0" in p["licence"]]
    parts = [
        (ROOT / "scripts/notices-header.md").read_text().strip(),
        "## Source code of MPL-2.0 packages\n\nThese are used unmodified. Their source code is published at these addresses.\n\n" + "\n".join(source),
        "## Packages\n\n| Package | Version | Licence |\n|---|---|---|\n" + "\n".join(rows),
        "## Licence texts",
    ]
    parts += [f"### {', '.join(names)}\n\n~~~~text\n{body.replace('~~~~', '~~~')}\n~~~~" for body, names in users.values()]
    (ROOT / "THIRD_PARTY_NOTICES.md").write_text("\n\n".join(parts) + "\n")
    print(f"{len(rows)} packages, {len(users)} licence texts, {len(missing)} packages published without one")


main()

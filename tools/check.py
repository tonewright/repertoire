# SPDX-FileCopyrightText: 2027 stringwright
# SPDX-License-Identifier: GPL-3.0-or-later

"""Check the package as an external consumer, then stage a verified release on request."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
CARGO = ["--locked", "--offline"]


def run(*args, cwd=ROOT):
    subprocess.run(args, cwd=cwd, check=True, timeout=300)


def output(*args):
    return subprocess.check_output(args, cwd=ROOT, text=True).strip()


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def verify_manifest(release):
    metadata = json.loads(output("cargo", "metadata", *CARGO, "--format-version", "1"))
    package = next(p for p in metadata["packages"] if p["id"] == metadata["resolve"]["root"])
    layout = next(p for p in metadata["packages"] if p["name"] == "repertoire-layout")
    require(not layout["dependencies"] and layout["version"] == package["version"], "Keep layout independent")
    require(Path(layout["manifest_path"]).resolve() == ROOT / "crates/layout/Cargo.toml", "Unexpected layout source")
    deps = [d for d in package["dependencies"] if d["name"] != "repertoire-layout"]
    expected = {"stave-doc", "stave-schema", "stave-intent", "stave-records", "file-version", "blake3-digest"}
    require({d["name"] for d in deps} == expected, "Review the direct dependencies")
    sources = {d["source"] for d in deps}
    require(len(sources) == 1 and re.fullmatch(r"git\+https://github\.com/tonewright/stave\?rev=[a-f0-9]{40}",
                                               sources.pop() or ""), "Use one pinned Stave revision")
    for item in metadata["packages"]:
        source = item["source"] or ""
        if item in (package, layout) or source.startswith("registry+https://github.com/rust-lang/crates.io-index"):
            continue
        require(re.fullmatch(r"git\+https://github\.com/tonewright/(stave|tacet|lexicon)\?rev=([a-f0-9]{40})#\2",
                             source), f"Review source for {item['name']}")
    require(package["license"] == "GPL-3.0-or-later", "Review the package license")
    require(all("custom-build" not in t["kind"] for t in package["targets"]), "Unexpected build script")
    require(package["name"] == "repertoire", "Unexpected package name")
    version = package["version"]
    if release:
        require(not output("git", "status", "--porcelain"), "Release requires a clean checkout")
        if os.getenv("GITHUB_REF_TYPE") == "tag":
            require(os.getenv("GITHUB_REF_NAME") == f"v{version}", "Tag and package version differ")
    return Path(metadata["target_directory"]), f"repertoire-{version}"


def check_guides(package, consumer):
    for guide in (package / "README.md", package / "API.md", package / "CHANGELOG.md", package / "SECURITY.md",
                  package / "RELEASING.md", *package.glob("docs/*.md")):
        text = guide.read_text(encoding="utf-8")
        for link in re.findall(r'(?:\]\(|href=")([^)"]+)', text):
            if link.startswith(("https://", "#")):
                continue
            path = (guide.parent / link.split("#")[0]).resolve()
            require(path.is_relative_to(package) and path.is_file(), f"Broken link in {guide.name}: {link}")
        snippets = re.findall(r"```rust\n(.*?)\n```", text, re.S)
        for index, code in enumerate(snippets):
            path = consumer / "src" / "bin" / f"{guide.stem.lower()}_{index}.rs"
            path.write_text("fn main() {\n" + code + "\n}\n", encoding="utf-8")
    require(any((consumer / "src/bin").glob("*.rs")), "Missing guide examples")


def archive_source(target, name):
    # Cargo's registry packaging removes git origins. Keep both the manifest and its lock.
    manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    files = {ROOT / "Cargo.toml", ROOT / "Cargo.lock"}
    for pattern in manifest["package"]["include"]:
        matches = {path for path in ROOT.glob(pattern.removesuffix("/**") + "/**/*"
                                             if pattern.endswith("/**") else pattern) if path.is_file()}
        require(matches, f"No files for {pattern}")
        files.update(matches)
    archive = target / "package" / (name + ".tar.gz")
    archive.parent.mkdir(parents=True, exist_ok=True)
    with tarfile.open(archive, "w:gz") as tgz:
        for path in sorted(files):
            require(path.resolve() == path and not path.is_symlink(), "Unexpected linked input")
            relative = path.relative_to(ROOT).as_posix()
            require(output("git", "ls-files", "--", relative) == relative, f"Untracked input: {relative}")
            tgz.add(path, f"{name}/{relative}", recursive=False)
    return archive


def check_consumer(archive, name):
    with tempfile.TemporaryDirectory(prefix="repertoire-") as directory:
        root = Path(directory).resolve()
        package = root / name
        with tarfile.open(archive, "r:gz") as source:
            for entry in source:
                target = (root / entry.name).resolve()
                require(entry.isfile() and target.is_relative_to(package), "Unexpected archive entry")
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_bytes(source.extractfile(entry).read())
        require((package / "cases/inspection.tsv").read_bytes() == (ROOT / "cases/inspection.tsv").read_bytes(),
                "The archive and checkout have different cases")
        run("cargo", "test", "--offline", "--locked", cwd=package)
        run("cargo", "test", *CARGO, "--no-default-features", cwd=package)
        run("cargo", "test", *CARGO, "--no-default-features", "--features", "stamp", cwd=package)
        library = root / "library"
        (library / "Light").mkdir(parents=True)
        (library / "Rain").mkdir()
        (library / "Light/overtone.mod.toml").write_text("format = 99\nname = 'Light Jacket'\n", encoding="utf-8")
        (library / "Rain/overtone.mod.toml").write_text("format = 100\nname = 'Changing Weather'\n", encoding="utf-8")
        if hasattr(os, "mkfifo"):
            (library / "Dangling").symlink_to(root / "Absent")
            (library / "Light/.overtone").mkdir()
            os.mkfifo(library / "Light/.overtone/state.toml")
            (library / "Other").symlink_to(library / "Light", target_is_directory=True)
        result = subprocess.run(["cargo", "run", *CARGO, "--example", "inspect", "--", library],
                                cwd=package, capture_output=True, text=True, timeout=180, check=True)
        guide = (package / "README.md").read_text(encoding="utf-8")
        shown = re.search(r"```text\n(.*?)```", guide, re.S).group(1)
        require(result.stdout.replace("\t", "  ") == shown, "The README shows another listing")
        consumer = root / "consumer"
        (consumer / "src/bin").mkdir(parents=True)
        example = re.search(r"```toml\n(.*?)\n```", guide, re.S).group(1)
        version = name.removeprefix("repertoire-")
        require(tomllib.loads(example)["dependencies"] == {"repertoire": {
            "git": "https://github.com/tonewright/repertoire", "tag": f"v{version}"}},
                "The README installs another version")
        require(f"\n## {version}\n" in (package / "CHANGELOG.md").read_text(encoding="utf-8"),
                "The changelog has no entry for this version")
        manifest = '[package]\nname = "reader"\nversion = "0.0.0"\nedition = "2024"\n'
        (consumer / "Cargo.toml").write_text(
            f'{manifest}[dependencies]\nrepertoire = {{ path = "../{name}" }}\n', encoding="utf-8")
        check_guides(package, consumer)
        run("cargo", "generate-lockfile", "--offline", cwd=consumer)
        for example in sorted((consumer / "src/bin").glob("*.rs")):
            run("cargo", "run", *CARGO, "--bin", example.stem, "--", library, cwd=consumer)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release", action="store_true", help="require a clean checkout and stage release files")
    args = parser.parse_args()
    target, name = verify_manifest(args.release)
    archive = archive_source(target, name)
    check_consumer(archive, name)
    if args.release:
        destination = target / "distribution" / name
        destination.mkdir(parents=True, exist_ok=True)
        lines = []
        for source in (archive, ROOT / "cases/inspection.tsv"):
            copied = Path(shutil.copyfile(source, destination / source.name))
            lines.append(f"{hashlib.sha256(copied.read_bytes()).hexdigest()}  {copied.name}\n")
        (destination / "SHA256SUMS").write_text("".join(lines), encoding="ascii", newline="\n")


if __name__ == "__main__":
    main()

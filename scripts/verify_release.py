"""Verify exact release archives from a single tested Windows Actions run.

Standard library only. No extraction, publication, or controller access.
"""
import argparse
import hashlib
from pathlib import Path
import re
import zipfile

VERSION = "0.18.0"
COMMON = {
    "ladder.exe", "BUILD.txt", "LICENSE", "README.md", "GUI-NEXT.md",
    "ACCEPTANCE-NEXT.md", "HELP.md", "RELEASE.md", "CHANGELOG.md",
    "TECHNICAL_DEBT.md", "TESTING.md", "ROADMAP.md", "TRACE.md",
    "COMPARE.md", "WORKSPACE.md", "ARCHITECTURE.md", "CONTRIBUTING.md",
    "FINAL_ACCEPTANCE.md", "FINAL_ACCEPTANCE_RUNBOOK.md",
    "FINAL_ENGINEERING_AUDIT.md", f"RELEASE-NOTES-{VERSION}.md",
    "samples/demo.lst", "samples/timer.lst", "samples/messages.lst",
}
NAMES = {
    "primary": f"ladder-next-{VERSION}-windows-x64.zip",
    "legacy": f"cioprg-ladder-v{VERSION}-windows-x64.zip",
}
FILES = {
    "primary": COMMON | {"ladder-next.exe", "Cargo.lock"},
    "legacy": COMMON | {"ladder-gui.exe"},
}


def verify(path, role, sha, run, accepted_hash=None):
    path = Path(path)
    if path.name != NAMES[role]:
        raise ValueError(f"Unexpected archive name: {path.name}")
    if not re.fullmatch(r"[0-9a-f]{40}", sha) or not re.fullmatch(r"[1-9][0-9]*", run):
        raise ValueError("Expected full lowercase commit SHA and numeric run ID")
    checksum = path.with_name(path.name + ".sha256").read_text(encoding="ascii").strip()
    match = re.fullmatch(r"([0-9a-fA-F]{64})  " + re.escape(path.name), checksum)
    if not match:
        raise ValueError(f"Invalid checksum manifest: {path.name}")
    with path.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    if digest != match[1].lower():
        raise ValueError(f"SHA-256 mismatch: {path.name}")
    if accepted_hash is not None:
        if not re.fullmatch(r"[0-9a-fA-F]{64}", accepted_hash) or digest != accepted_hash.lower():
            raise ValueError(f"Owner-accepted SHA-256 mismatch: {path.name}")
    with zipfile.ZipFile(path) as z:
        names = z.namelist()
        if len(names) != len(set(names)):
            raise ValueError("Duplicate ZIP entries")
        files = {n for n in names if not n.endswith("/")}
        if files != FILES[role] or any(n.endswith("/") and n != "samples/" for n in names):
            raise ValueError(f"Unexpected ZIP contents: missing={sorted(FILES[role]-files)}, extra={sorted(files-FILES[role])}")
        if any(z.getinfo(n).file_size == 0 for n in files):
            raise ValueError("Empty required package entry")
        if z.testzip() is not None:
            raise ValueError("ZIP CRC check failed")
        lines = z.read("BUILD.txt").decode("utf-8-sig").splitlines()
        expected = {
            "version": VERSION, "core_version": VERSION, "role": role,
            "target": "x86_64-pc-windows-msvc", "sha": sha, "run": run,
        }
        for key, value in expected.items():
            matching = [line for line in lines if line.startswith(key + "=")]
            if matching != [f"{key}={value}"]:
                raise ValueError(f"Invalid or duplicate BUILD.txt field: {key}")
        if len([line for line in lines if line.startswith("rustc ")]) != 1:
            raise ValueError("Missing or duplicate rustc version")
    print(f"{role}: {path.name} SHA256={digest}; BUILD and contents PASS")
    return digest


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--sha", required=True)
    p.add_argument("--run", required=True)
    p.add_argument("--primary", required=True, type=Path)
    p.add_argument("--legacy", required=True, type=Path)
    p.add_argument("--primary-sha256")
    p.add_argument("--legacy-sha256")
    args = p.parse_args()
    if (args.primary_sha256 is None) != (args.legacy_sha256 is None):
        p.error("Supply both accepted hashes or neither")
    try:
        verify(args.primary, "primary", args.sha, args.run, args.primary_sha256)
        verify(args.legacy, "legacy", args.sha, args.run, args.legacy_sha256)
    except (ValueError, OSError, zipfile.BadZipFile, RuntimeError) as e:
        p.exit(1, f"Release verification failed: {e}\n")


if __name__ == "__main__":
    main()

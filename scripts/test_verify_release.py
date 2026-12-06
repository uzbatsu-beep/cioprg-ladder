import hashlib
from pathlib import Path
import tempfile
import unittest
import warnings
import zipfile
from verify_release import FILES, NAMES, VERSION, verify

SHA = "a" * 40
RUN = "12345"


class ReleaseGateTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)

    def make(self, role="primary", *, missing=None, extra=None, fields=None, duplicate=False):
        path = self.root / NAMES[role]
        build = {
            "version": VERSION, "core_version": VERSION, "role": role,
            "target": "x86_64-pc-windows-msvc", "sha": SHA, "run": RUN,
        }
        build.update(fields or {})
        with zipfile.ZipFile(path, "w") as z:
            for name in sorted(FILES[role] - ({missing} if missing else set())):
                if name == "BUILD.txt":
                    z.writestr(name, "\n".join(f"{k}={v}" for k, v in build.items()) + "\nrustc 1.95.0\n")
                else:
                    z.writestr(name, "fixture")
            if extra:
                z.writestr(extra, "extra")
            if duplicate:
                with warnings.catch_warnings():
                    warnings.simplefilter("ignore", UserWarning)
                    z.writestr("BUILD.txt", "duplicate")
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        path.with_name(path.name + ".sha256").write_text(f"{digest}  {path.name}\n", encoding="ascii")
        return path, digest

    def test_primary_and_legacy(self):
        for role in NAMES:
            path, digest = self.make(role)
            self.assertEqual(verify(path, role, SHA, RUN, digest), digest)

    def test_wrong_accepted_hash(self):
        path, _ = self.make()
        with self.assertRaises(ValueError):
            verify(path, "primary", SHA, RUN, "0" * 64)

    def test_archive_tampering(self):
        path, _ = self.make()
        with path.open("ab") as stream:
            stream.write(b"tampered")
        with self.assertRaises(ValueError):
            verify(path, "primary", SHA, RUN)

    def test_bad_manifest(self):
        path, digest = self.make()
        path.with_name(path.name + ".sha256").write_text(f"{digest}  wrong.zip\n")
        with self.assertRaises(ValueError):
            verify(path, "primary", SHA, RUN)

    def test_missing_acceptance(self):
        path, _ = self.make(missing="FINAL_ACCEPTANCE.md")
        with self.assertRaises(ValueError):
            verify(path, "primary", SHA, RUN)

    def test_extra_and_unsafe_entry(self):
        for extra in ["ladder-gui.exe", "../private.lst"]:
            path, _ = self.make(extra=extra)
            with self.assertRaises(ValueError):
                verify(path, "primary", SHA, RUN)

    def test_duplicate_entry(self):
        path, _ = self.make(duplicate=True)
        with self.assertRaises(ValueError):
            verify(path, "primary", SHA, RUN)

    def test_build_metadata_mismatch(self):
        for key, value in [("sha", "b"*40), ("run", "99"), ("version", "0.17.0"),
                           ("core_version", "0.15.9"), ("role", "legacy"), ("target", "wrong")]:
            path, _ = self.make(fields={key: value})
            with self.assertRaises(ValueError, msg=key):
                verify(path, "primary", SHA, RUN)

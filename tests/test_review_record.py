# Tests review packaging and refusals using disposable Git repositories and synthetic runners.

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


PROJECT = Path(__file__).resolve().parent.parent
FIXTURES = (
    "tools/review-record",
    "fixtures/cell-current/input-manifest-r2-readiness.json",
    "fixtures/cell-current/reference-profile-r2-readiness-provisional.json",
    "docs/superpowers/specs/2026-08-29-cell-current-native-recipe.md",
    "docs/benchmarks/results/2026-08-29-cell-current-native-recipe-approval.md",
    "fixtures/cell-current/input-manifest-r2.json",
    "fixtures/cell-current/reference-profile-r2-provisional.json",
    "fixtures/cell-current/reference-profile-r2-readiness-settling-provisional.json",
)


class ReviewRecordTests(unittest.TestCase):
    # Build a fresh fake checkout; no command writes to the real project repository.
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory(prefix="droop-review-record-test-")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name) / "repo"
        self.root.mkdir()
        for relative in FIXTURES:
            destination = self.root / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(PROJECT / relative, destination)
        (self.root / ".gitignore").write_text("/target\n")
        self.git("init", "--quiet")
        self.git("add", ".")
        self.git("-c", "user.name=Synthetic Test", "-c", "user.email=test@example.invalid",
                 "-c", "commit.gpgsign=false", "commit", "--quiet", "-m", "Synthetic fixture")
        self.commit = self.git("rev-parse", "HEAD").strip()
        self.artifact = Path(self.temporary.name) / "synthetic-review.txt"
        self.artifact.write_bytes(b"Synthetic review fixture for software tests only.\n")
        self.runner = self.root / "target" / "runner"
        self.runner.parent.mkdir()
        self.runner.write_bytes(b"synthetic runner; never executed")
        self.output = Path(self.temporary.name) / "record.json"

    # Constrain every test Git operation to the disposable repository.
    def git(self, *arguments):
        environment = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
        return subprocess.check_output(
            ["git", "-C", str(self.root), *arguments], env=environment, stderr=subprocess.PIPE,
        ).decode()

    # Invoke the copied helper as an operator would, with explicit synthetic review inputs.
    def invoke(self, *arguments):
        return subprocess.run([
            sys.executable, str(self.root / "tools/review-record"),
            "--approved-review-artifact", str(self.artifact),
            "--reviewed-commit", self.commit,
            "--runner", str(self.runner), "--output", str(self.output), *arguments,
        ], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, timeout=10)

    # Check refusals leave no purported review record behind.
    def assert_refused(self, result, message):
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(message, result.stderr)
        self.assertFalse(self.output.exists())

    # Compare generated identities to independently hashed exact source bytes.
    def test_packages_exact_supplied_files_without_claiming_authentication(self):
        result = self.invoke()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("does not authenticate", result.stdout)
        record = json.loads(self.output.read_bytes())
        self.assertEqual(record["format_version"], 2)
        self.assertEqual(record["implementation_commit"], self.commit)
        self.assertEqual(record["reviewer"], "independent")
        self.assertEqual(record["verdict"], "approved")
        self.assertEqual(record["reviewed_non_build_untracked_allowlist"], [])
        self.assertEqual(record["independent_code_review_sha256"],
                         hashlib.sha256(self.artifact.read_bytes()).hexdigest())
        identity = record["run_identity"]
        for field, path in [
            ("input_manifest_sha256", self.root / FIXTURES[1]),
            ("profile_sha256", self.root / FIXTURES[2]),
            ("executable_sha256", self.runner),
        ]:
            self.assertEqual(identity[field], hashlib.sha256(path.read_bytes()).hexdigest())
        self.assertEqual(identity["executable_byte_len"], self.runner.stat().st_size)
        self.assertEqual(identity["native_tool_sha256"],
                         json.loads((self.root / FIXTURES[1]).read_bytes())["ngspice"]["executable_sha256"])
        self.assertEqual(self.git("status", "--porcelain", "--untracked-files=all"), "")

    def test_explicit_legacy_pair_keeps_its_original_identity(self):
        manifest = self.root / "fixtures/cell-current/input-manifest-r2.json"
        profile = self.root / "fixtures/cell-current/reference-profile-r2-provisional.json"
        result = self.invoke("--input-manifest", str(manifest), "--profile", str(profile))
        self.assertEqual(result.returncode, 0, result.stderr)
        identity = json.loads(self.output.read_bytes())["run_identity"]
        self.assertEqual(identity["input_manifest_sha256"], hashlib.sha256(manifest.read_bytes()).hexdigest())
        self.assertEqual(identity["profile_sha256"], hashlib.sha256(profile.read_bytes()).hexdigest())

    def test_explicit_approved_settling_profile_binds_its_exact_identity(self):
        profile = self.root / FIXTURES[-1]
        result = self.invoke("--profile", str(profile))
        self.assertEqual(result.returncode, 0, result.stderr)
        identity = json.loads(self.output.read_bytes())["run_identity"]
        self.assertEqual(identity["profile_sha256"], hashlib.sha256(profile.read_bytes()).hexdigest())

    # Reject a tracked edit even when the operator supplies the current commit.
    def test_refuses_dirty_tracked_file(self):
        (self.root / ".gitignore").write_text("/target\n/something-else\n")
        self.assert_refused(self.invoke(), "must be clean")

    # Reject untracked non-build content that the reviewed commit does not cover.
    def test_refuses_untracked_file(self):
        (self.root / "unexpected.txt").write_text("unreviewed")
        self.assert_refused(self.invoke(), "must be clean")

    # Require the explicit reviewed commit to equal HEAD, not an old identity or symbolic ref.
    def test_refuses_stale_or_symbolic_commit(self):
        self.assert_refused(self.invoke("--reviewed-commit", "0" * 40), "HEAD does not match")
        self.assert_refused(self.invoke("--reviewed-commit", "HEAD"), "40 lowercase")

    # Refuse an external profile whose manifest binding was changed.
    def test_refuses_tampered_profile_binding(self):
        profile = json.loads((self.root / FIXTURES[2]).read_bytes())
        profile["input_manifest_sha256"] = "0" * 64
        path = Path(self.temporary.name) / "profile.json"
        path.write_text(json.dumps(profile))
        self.assert_refused(self.invoke("--profile", str(path)), "profile does not bind")

    # Reject changed historical documents without rewriting their approved constants.
    def test_refuses_tampered_r2_spec(self):
        path = Path(self.temporary.name) / "spec.md"
        path.write_bytes((self.root / FIXTURES[3]).read_bytes() + b"\nchanged\n")
        self.assert_refused(self.invoke("--native-recipe-spec", str(path)), "preserved approved R2 digest")

    # Existing output files and links must survive collision attempts unchanged.
    def test_refuses_output_collisions(self):
        self.output.write_bytes(b"existing")
        result = self.invoke()
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.output.read_bytes(), b"existing")
        self.output.unlink()
        self.output.symlink_to(self.artifact)
        original = self.artifact.read_bytes()
        self.assertNotEqual(self.invoke().returncode, 0)
        self.assertTrue(self.output.is_symlink())
        self.assertEqual(self.artifact.read_bytes(), original)

    # Even ignored build directories cannot hold the output record inside the checkout.
    def test_refuses_output_inside_checkout(self):
        path = self.root / "target" / "record.json"
        self.assert_refused(self.invoke("--output", str(path)), "outside the reviewed checkout")
        self.assertFalse(path.exists())

    # Read boundaries reject symlinks and FIFOs instead of following or blocking on them.
    def test_refuses_linked_review_and_nonregular_runner(self):
        link = Path(self.temporary.name) / "linked-review"
        link.symlink_to(self.artifact)
        self.assert_refused(self.invoke("--approved-review-artifact", str(link)), "Review record refused")
        self.runner.unlink()
        os.mkfifo(self.runner)
        self.assert_refused(self.invoke(), "nonempty regular file")

    # Enforce exact file-size caps before reading large or empty synthetic artifacts.
    def test_refuses_empty_or_oversized_runner_and_review(self):
        self.runner.write_bytes(b"")
        self.assert_refused(self.invoke(), "nonempty regular file")
        with self.runner.open("wb") as runner:
            runner.truncate(64 * 1024 * 1024 + 1)
        self.assert_refused(self.invoke(), "nonempty regular file")
        self.runner.write_bytes(b"runner")
        with self.artifact.open("wb") as artifact:
            artifact.truncate(1024 * 1024 + 1)
        self.assert_refused(self.invoke(), "nonempty regular file")


if __name__ == "__main__":
    unittest.main()

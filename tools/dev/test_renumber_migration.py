"""tools/dev/renumber-migration moves a new migration to a free number and changes nothing that is recorded."""
import pathlib
import sys
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools/dev"))
import sealed_tests  # noqa: E402,F401  First: a sealed home, no AI keys, no keyring (#163).
import json
import os
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[2]
MIGRATIONS, FIXTURES = "crates/store/migrations", "tests/fixtures/store"
CONSTANTS = "crates/store/tests/common/readers.rs"
NAMES = ("flyway-history.json", "flyway-table.json", "schema.json")


class RenumberMigrationTests(unittest.TestCase):
    """A clone with this repository's own migrations, where main ends and a branch adds one."""

    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        for folder in (MIGRATIONS, FIXTURES):
            shutil.copytree(ROOT / folder, self.root / folder)
        (self.root / "tools/dev").mkdir(parents=True)
        shutil.copy2(ROOT / "tools/dev/renumber-migration", self.root / "tools/dev/renumber-migration")
        self.last = max(int(path.name[1:].split("__")[0]) for path in (self.root / MIGRATIONS).glob("V*.sql"))
        self.write(CONSTANTS, "const OLDER: u64 = 2;\n")
        self.git("init", "-qb", "main")
        self.commit("main")
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")

    def git(self, *arguments, check=True):
        done = subprocess.run(["git", "-c", "user.name=T", "-c", "user.email=t@example.test", "-c", "core.hooksPath=",
                               *arguments], cwd=self.root, capture_output=True, text=True, timeout=60,
                              env={**os.environ, "GIT_CEILING_DIRECTORIES": str(self.root.parent)})
        if check:
            self.assertEqual(0, done.returncode, done.stderr)
        return done.stdout

    def commit(self, subject):
        self.git("add", "-A")
        self.git("commit", "-qm", subject)

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def read(self, name):
        return (self.root / name).read_text()

    def add(self, number, words, table):
        self.write(f"{MIGRATIONS}/V{number}__{words}.sql", f"CREATE TABLE {table}(id TEXT PRIMARY KEY);\n")
        return f"V{number}__{words}.sql"

    def move(self, name, number):
        done = subprocess.run([self.root / "tools/dev/renumber-migration", name, str(number)], cwd=self.root,
                              capture_output=True, text=True, timeout=60,
                              env={**os.environ, "GIT_CEILING_DIRECTORIES": str(self.root.parent)})
        return done.returncode, done.stdout + done.stderr

    def fixtures(self):
        return [self.read(f"{FIXTURES}/{name}") for name in NAMES]

    def history(self):
        return [row["script"] for row in json.loads(self.read(f"{FIXTURES}/flyway-history.json"))["rows"]]

    def test_the_fixtures_of_this_repository_come_out_as_they_are(self):
        before = self.fixtures()
        last = next((self.root / MIGRATIONS).glob(f"V{self.last}__*.sql")).name
        code, output = self.move(last, self.last)
        self.assertEqual(0, code, output)
        self.assertEqual(before, self.fixtures())

    def test_two_branches_with_the_same_number_are_told_apart_in_a_merge(self):
        taken = self.last + 1
        self.git("checkout", "-qb", "films")
        name = self.add(taken, "watching", "watched")
        self.write(f"{MIGRATIONS}/{name}.conf", "executeInTransaction=false\n")
        self.write(CONSTANTS, f"const OLDER: u64 = 2;\nconst WATCHING: u64 = {taken};\n")
        self.write("docs/films.md", f"See V{taken}__watching.sql.\nV{taken} adds it.\n")
        self.assertEqual(0, self.move(name, taken)[0])
        self.commit("films")
        self.git("checkout", "-q", "main")
        name = self.add(taken, "corrected", "corrected")
        self.write(CONSTANTS, f"const OLDER: u64 = 2;\nconst CORRECTED: u64 = {taken};\n")
        self.assertEqual(0, self.move(name, taken)[0])
        self.commit("audiobooks")
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")
        self.git("checkout", "-q", "films")
        self.git("merge", "main", check=False)
        self.assertIn("<<<<<<<", self.read(f"{FIXTURES}/schema.json"))
        self.write(CONSTANTS, f"const CORRECTED: u64 = {taken};\nconst WATCHING: u64 = {taken};\n")
        self.git("add", CONSTANTS)

        code, output = self.move(f"{MIGRATIONS}/V{taken}__watching.sql", taken + 1)
        self.assertEqual(0, code, output)
        self.assertEqual([f"V{taken}__corrected.sql", f"V{taken + 1}__watching.sql"], self.history()[-2:])
        self.assertTrue((self.root / f"{MIGRATIONS}/V{taken + 1}__watching.sql.conf").exists())
        self.assertFalse((self.root / f"{MIGRATIONS}/V{taken}__watching.sql").exists())
        self.assertEqual(f"const CORRECTED: u64 = {taken};\nconst WATCHING: u64 = {taken + 1};\n", self.read(CONSTANTS))
        self.assertEqual(f"See V{taken + 1}__watching.sql.\nV{taken} adds it.\n", self.read("docs/films.md"))
        self.assertIn("docs/films.md:2", output)
        steps = json.loads(self.read(f"{FIXTURES}/schema.json"))["steps"]
        self.assertEqual([str(taken), str(taken + 1)], [step["version"] for step in steps[-2:]])

    def test_several_new_migrations_move_from_the_last_one(self):
        first, second = self.last + 1, self.last + 2
        self.add(first, "taken", "taken")
        self.add(first, "one", "one")
        self.add(second, "two", "two")
        before = self.fixtures()
        self.commit("three")
        code, output = self.move(f"V{second}__two.sql", second + 1)
        self.assertEqual(1, code)
        self.assertIn(f"Two migrations have {first}", output)
        self.assertEqual(before, self.fixtures())
        code, output = self.move(f"V{first}__one.sql", second)
        self.assertEqual(0, code, output)
        self.assertEqual([f"V{first}__taken.sql", f"V{second}__one.sql", f"V{second + 1}__two.sql"], self.history()[-3:])

    def test_what_would_be_wrong_is_refused_before_anything_changes(self):
        name = self.add(self.last + 1, "new", "new")
        self.commit("new")
        old = next((self.root / MIGRATIONS).glob(f"V{self.last}__*.sql")).name
        for (file, number), problem in {
            (old, self.last + 2): "is on main",
            (name, self.last): "belongs to",
            (name, 18): "Take a higher number",
            ("V999__none.sql", 1000): "is not a migration",
        }.items():
            with self.subTest(problem=problem):
                code, output = self.move(file, number)
                self.assertEqual(1, code)
                self.assertIn(problem, output)
                self.assertEqual("", self.git("status", "--short"))

    def test_a_number_left_out_is_named(self):
        name = self.add(self.last + 1, "new", "new")
        self.commit("new")
        code, output = self.move(name, self.last + 3)
        self.assertEqual(1, code)
        self.assertIn(f"No migration has {self.last + 1}", output)

    def test_a_changed_older_migration_stops_it(self):
        path = f"{MIGRATIONS}/V1__installation_and_owner.sql"
        self.write(path, self.read(path) + "CREATE TABLE sneaked_in(id TEXT);\n")
        name = self.add(self.last + 1, "new", "new")
        before = self.fixtures()
        code, output = self.move(name, self.last + 1)
        self.assertEqual(1, code)
        self.assertIn("A released migration never changes", output)
        self.assertEqual(before, self.fixtures())


if __name__ == "__main__":
    unittest.main()

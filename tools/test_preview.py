"""Tests for tools/preview.py: python -m unittest discover -s tools -p test_preview.py"""

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import preview  # noqa: E402

INDEX = '<!doctype html>\n<html>\n<head>\n<title>OOTRR Web</title>\n<script type="module" src="app.js"></script>\n</head>\n<body>\n<div class="app"></div>\n</body>\n</html>\n'
TOML = '[workspace.package]\nversion = "0.8.3"\n\n[workspace.metadata.nightly]\nnext = "0.9.0"\n'
LOCK = '# lock\n\n[[package]]\nname = "ootrr"\nversion = "0.8.3"\n'


def write(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def run(repo: Path, *args: str) -> str:
    return subprocess.run(["git", "-C", str(repo), "-c", "user.name=t", "-c", "user.email=t@example.invalid", *args], check=True, capture_output=True, text=True).stdout.strip()


def commit(repo: Path, subject: str, files: dict[str, str]) -> str:
    for name, text in files.items():
        write(repo / name, text)
    run(repo, "add", "-A")
    run(repo, "commit", "-q", "--allow-empty", "-m", subject)
    return run(repo, "rev-parse", "HEAD")


class Case(unittest.TestCase):
    def setUp(self) -> None:
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)

    def tearDown(self) -> None:
        self.tmp.cleanup()

    def repo(self, name: str) -> Path:
        path = self.root / name
        path.mkdir()
        run(path, "init", "-q", "-b", "nightly")
        return path

    def site(self, name: str, label: str, sha: str, date: str, mark: str = "one") -> Path:
        builds = self.root / name
        write(builds / "a" / "build.json", json.dumps({"label": label, "sha": sha, "version": "v", "date": date, "subject": "<b> & more", "repo": "o/r"}))
        write(builds / "a" / "index.html", mark)
        return builds

    def test_slug_is_one_safe_folder_name(self) -> None:
        self.assertEqual(preview.slug("refs/heads/pr/kf-rock-11"), "pr-kf-rock-11")
        self.assertEqual(preview.slug("../.."), "build")
        for ref in ("a/../b", "x y", "..a..", "é"):
            self.assertRegex(preview.slug(ref), r"^[A-Za-z0-9_-][A-Za-z0-9_.-]*$")
            self.assertNotIn("..", preview.slug(ref))

    def test_request_reads_a_publish_tag_then_the_input_then_the_push(self) -> None:
        sha = "a" * 40
        tag = f"refs/tags/publish/20260101000000/{sha}/pr/kf-rock-11"
        self.assertEqual(preview.request(tag, "", "b" * 40, "x"), (sha, "pr/kf-rock-11"))
        branch = "refs/heads/early-access-preview"
        self.assertEqual(preview.request(branch, "feat/x", sha, "early-access-preview"), ("feat/x", "feat/x"))
        self.assertEqual(preview.request(branch, "", sha, "early-access-preview"), (sha, "early-access-preview"))
        for bad in ("refs/tags/publish/feat", f"refs/tags/publish/1/{sha[:7]}/feat", f"refs/tags/publish/1/{sha}"):
            with self.assertRaises(SystemExit):
                preview.request(bad, "", sha, "x")

    def test_plan_takes_the_branch_and_the_nightly_it_started_from(self) -> None:
        up = self.repo("up")
        base = commit(up, "base", {"site/make.mjs": "x"})
        src = self.root / "src"
        subprocess.run(["git", "clone", "-q", str(up), str(src)], check=True, capture_output=True)
        run(src, "checkout", "-q", "-b", "feat/x")
        head = commit(src, "work", {"a": "1"})
        commit(up, "later nightly", {"b": "2"})
        pages = self.root / "pages"
        pages.mkdir()
        got = preview.plan(src, pages, "feat/x", False, str(up))
        self.assertEqual([(g["label"], g["sha"], g["branch"], g["base"]) for g in got], [("feat-x", head, "feat/x", base), ("nightly", base, "nightly", base)])
        self.assertRegex(got[0]["base_date"], r"^\d{4}-\d\d-\d\dT")
        write(pages / "prerelease" / "nightly" / base[:7] / "build.json", "{}")
        self.assertEqual(preview.plan(src, pages, "feat/x", False, str(up)), got[:1])
        self.assertEqual(preview.plan(src, pages, "feat/x", True, str(up)), got)

    def test_plan_base_is_the_latest_nightly_merged_in(self) -> None:
        up = self.repo("up")
        commit(up, "base", {"site/make.mjs": "x"})
        src = self.root / "src"
        subprocess.run(["git", "clone", "-q", str(up), str(src)], check=True, capture_output=True)
        run(src, "checkout", "-q", "-b", "feat/x")
        commit(src, "work", {"a": "1"})
        merged = commit(up, "second nightly", {"b": "2"})
        commit(up, "third nightly", {"c": "3"})
        run(src, "fetch", "-q", str(up), "nightly")
        run(src, "merge", "-q", "--no-edit", merged)
        head = run(src, "rev-parse", "HEAD")
        got = preview.plan(src, self.root, "feat/x", False, str(up))
        self.assertEqual([(g["label"], g["sha"], g["base"]) for g in got], [("feat-x", head, merged), ("nightly", merged, merged)])

    def test_plan_without_a_common_commit_has_no_base(self) -> None:
        up = self.repo("up")
        commit(up, "nightly", {"site/make.mjs": "x"})
        src = self.repo("src")
        head = commit(src, "unrelated", {"site/make.mjs": "y"})
        got = preview.plan(src, self.root, "feat/x", False, str(up))
        self.assertEqual(got, [{"label": "feat-x", "sha": head, "branch": "feat/x", "base": "", "base_date": ""}])

    def test_bar_names_branch_commit_base_and_version(self) -> None:
        src = self.repo("src")
        sha = commit(src, "s", {"Cargo.toml": TOML, "Cargo.lock": LOCK})
        base = "c" * 40
        dist = self.root / "dist"
        write(dist / "index.html", INDEX)
        preview.finish(src, dist, "feat-x", "o/r", "feat/x", base, "2026-11-20T10:00:00+00:00")
        index = (dist / "index.html").read_text(encoding="utf-8")
        self.assertIn(f'<a href="https://github.com/o/r/commit/{sha}">{sha[:7]}</a>', index)
        self.assertIn(f'Based on nightly <a href="{preview.UPSTREAM}/commit/{base}">ccccccc</a>, 2026-11-20', index)
        self.assertIn("Branch <b>feat/x</b>", index)
        self.assertIn("OOTRR version 0.8.3", index)
        self.assertNotIn("behind", index)
        none = self.root / "dist2"
        write(none / "index.html", INDEX)
        preview.finish(src, none, "feat-x", "o/r", "feat/x", "", "")
        text = (none / "index.html").read_text(encoding="utf-8")
        self.assertIn("No commit in common with upstream nightly", text)
        self.assertNotIn("Based on nightly", text)
        nightly = self.root / "dist3"
        write(nightly / "index.html", INDEX)
        preview.finish(src, nightly, "nightly", "o/r", "nightly", sha, "d")
        text = (nightly / "index.html").read_text(encoding="utf-8")
        self.assertIn(f"{preview.UPSTREAM}/commit/{sha}", text)
        self.assertNotIn("Branch <b>", text)

    def test_bar_escapes_odd_branch_names(self) -> None:
        src = self.repo("src")
        commit(src, "s", {"Cargo.toml": TOML, "Cargo.lock": LOCK})
        dist = self.root / "dist"
        write(dist / "index.html", INDEX)
        odd = 'x"><script>alert(1)</script>&'
        preview.finish(src, dist, "x", "o/r", odd, "e" * 40, '"><b>')
        index = (dist / "index.html").read_text(encoding="utf-8")
        self.assertNotIn("<script>alert", index)
        self.assertIn("x&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;&amp;", index)
        self.assertIn("&quot;&gt;.</span>", index)

    def test_index_shows_the_base_and_copes_with_old_builds(self) -> None:
        pages = self.root / "pages"
        old, new = "1" * 40, "2" * 40
        preview.publish(pages, self.site("one", "feat-x", old, "2026-01-01T00:00:00Z"), False)
        builds = self.site("two", "feat-y", new, "2026-01-02T00:00:00Z")
        info = json.loads((builds / "a" / "build.json").read_text(encoding="utf-8"))
        info["base"] = "f" * 40
        write(builds / "a" / "build.json", json.dumps(info))
        preview.publish(pages, builds, False)
        index = (pages / "early-access" / "index.html").read_text(encoding="utf-8")
        self.assertIn(f"{preview.UPSTREAM}/commit/{'f' * 40}", index)
        self.assertEqual(index.count("based on nightly"), 1)

    def test_plan_refuses_a_commit_without_the_web_build(self) -> None:
        src = self.repo("src")
        commit(src, "old", {"a": "1"})
        with self.assertRaises(SystemExit):
            preview.plan(src, self.root, "old", False, str(src))

    def test_stamp_and_finish_name_the_build(self) -> None:
        src = self.repo("src")
        sha = commit(src, "A <change>", {"Cargo.toml": TOML, "Cargo.lock": LOCK})
        self.assertEqual(preview.stamp(src), f"0.9.0-preview.g{sha[:7]}")
        dist = self.root / "dist"
        write(dist / "index.html", INDEX)
        write(dist / "js" / "menu.js", f'h("a", {{ href: "{preview.UPSTREAM}", rel: "noopener" }}, "Source")')
        write(dist / "js" / "store.js", 'paths: { name: "My Seed" }')
        info = preview.finish(src, dist, "feat/x", "o/r")
        index = (dist / "index.html").read_text(encoding="utf-8")
        self.assertIn(f"<title>OOTRR feat-x {sha[:7]}</title>", index)
        self.assertLess(index.index('src="isolate.js"'), index.index("</head>"))
        self.assertIn("use a spare save", index)
        self.assertIn(f"https://github.com/o/r/tree/{sha}", (dist / "js" / "menu.js").read_text(encoding="utf-8"))
        self.assertIn(f'name: "ootrr-{info["version"]}"', (dist / "js" / "store.js").read_text(encoding="utf-8"))
        self.assertEqual(json.loads((dist / "build.json").read_text(encoding="utf-8")), info)
        self.assertEqual(info["subject"], "A <change>")
        self.assertTrue((dist / "isolate.js").is_file() and (dist / "preview.css").is_file())

    def test_publish_keeps_every_build_and_never_overwrites(self) -> None:
        pages = self.root / "pages"
        write(pages / "CNAME", "example.invalid\n")
        old, new = "1" * 40, "2" * 40
        preview.publish(pages, self.site("one", "feat-x", old, "2026-01-01T00:00:00Z"), False)
        preview.publish(pages, self.site("two", "feat-x", new, "2026-01-02T00:00:00Z"), False)
        again = self.site("three", "feat-x", old, "2026-01-01T00:00:00Z", "changed")
        self.assertEqual(preview.publish(pages, again, False), [])
        first = pages / "prerelease" / "feat-x" / old[:7] / "index.html"
        self.assertEqual(first.read_text(encoding="utf-8"), "one")
        self.assertIn(f"url={new[:7]}/", (pages / "prerelease" / "feat-x" / "index.html").read_text(encoding="utf-8"))
        index = (pages / "early-access" / "index.html").read_text(encoding="utf-8")
        self.assertIn(f'href="../prerelease/feat-x/{new[:7]}/"', index)
        self.assertLess(index.index(new[:7]), index.index(old[:7]))
        self.assertIn("&lt;b&gt; &amp; more", index)
        self.assertEqual((pages / "CNAME").read_text(encoding="utf-8"), "example.invalid\n")
        preview.publish(pages, again, True)
        self.assertEqual(first.read_text(encoding="utf-8"), "changed")

    def test_the_root_leads_to_upstream_and_old_builds_link_to_the_list(self) -> None:
        pages = self.root / "pages"
        old = pages / "prerelease" / "feat-x" / "1111111"
        write(old / "build.json", (self.site("old", "feat-x", "1" * 40, "2026-01-01T00:00:00Z") / "a" / "build.json").read_text(encoding="utf-8"))
        write(old / "index.html", '<body><a href="../../../">All previews</a></body>\n')
        newer = pages / "prerelease" / "feat-x" / "4444444" / "index.html"
        write(newer, '<body><a class="preview-all" href="../../../">All previews</a></body>\n')
        preview.publish(pages, self.site("new", "feat-y", "2" * 40, "2026-01-02T00:00:00Z"), False)
        self.assertIn('class="preview-all" href="../../../early-access/">All previews', newer.read_text(encoding="utf-8"))
        home = (pages / "index.html").read_text(encoding="utf-8")
        self.assertIn('content="0; url=https://ootrando.github.io/ootrr/"', home)
        self.assertNotIn("prerelease", home)
        self.assertIn('href="../../../early-access/">All previews', (old / "index.html").read_text(encoding="utf-8"))

    def published_three(self) -> Path:
        pages = self.root / "pages"
        for n, (label, sha) in enumerate((("feat-x", "1" * 40), ("feat-x", "2" * 40), ("pr-y", "3" * 40))):
            preview.publish(pages, self.site(f"s{n}", label, sha, f"2026-01-0{n + 1}T00:00:00Z"), False)
        return pages

    def listing(self, pages: Path) -> str:
        return (pages / "early-access" / "index.html").read_text(encoding="utf-8")

    def test_remove_one_build_keeps_the_others(self) -> None:
        pages = self.published_three()
        self.assertEqual(preview.remove(pages, "feat-x/2222222"), ["feat-x/2222222"])
        self.assertFalse((pages / "prerelease" / "feat-x" / "2222222").exists())
        self.assertNotIn("2222222", self.listing(pages))
        self.assertIn("1111111", self.listing(pages))
        self.assertIn("url=1111111/", (pages / "prerelease" / "feat-x" / "index.html").read_text(encoding="utf-8"))
        self.assertIn(preview.HOME_URL, (pages / "index.html").read_text(encoding="utf-8"))

    def test_remove_takes_a_branch_an_address_or_several(self) -> None:
        pages = self.published_three()
        address = f"https://example.invalid/prerelease/pr-y/{'3' * 7}/?a=1"
        self.assertEqual(preview.remove(pages, f"{address}, feat-x"), ["pr-y/3333333", "feat-x/1111111", "feat-x/2222222"])
        self.assertEqual(list((pages / "prerelease").iterdir()), [])
        self.assertIn("no previews", self.listing(pages))

    def test_remove_takes_a_branch_name_and_a_full_commit(self) -> None:
        pages = self.published_three()
        self.assertEqual(preview.remove(pages, f"pr/y/{'3' * 40}"), ["pr-y/3333333"])
        self.assertFalse((pages / "prerelease" / "pr-y").exists())

    def test_remove_does_nothing_when_a_name_is_unknown(self) -> None:
        pages = self.published_three()
        for bad in ("nope", "feat-x/9999999", "..", "../..", "prerelease/", "https://example.invalid/early-access/", "feat-x/1111111 nope", " "):
            with self.assertRaises(SystemExit):
                preview.remove(pages, bad)
        self.assertEqual(len(preview.read_builds(pages / "prerelease")), 3)

    def test_publish_fails_over_the_size_limit(self) -> None:
        with self.assertRaises(SystemExit):
            preview.publish(self.root / "pages", self.site("one", "x", "3" * 40, "2026-01-01T00:00:00Z"), False, limit=10)


if __name__ == "__main__":
    unittest.main()

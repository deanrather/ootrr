"""Early access previews of the web build: one folder per commit, never overwritten.

python tools/preview.py request --github-ref <ref> --asked <ref input> --sha <sha> --ref-name <name>
    Prints what a workflow run was asked to publish. A publish/<unique>/<commit>/<branch> tag
    names it, else the ref input, else the pushed commit.

python tools/preview.py plan --src <checkout> --pages <published site> --label <branch> [--replace]
    Prints the builds to make as JSON: the checkout's commit, and the upstream nightly commit
    it started from, each only if it is not published yet. Each carries the branch name and the
    nightly commit it is based on (empty when it has none in common with upstream), worked out
    here, where the whole history is fetched.

python tools/preview.py stamp --src <checkout>
    Gives the checkout the version <next release>-preview.g<commit>.

python tools/preview.py finish --src <checkout> --dist <site/dist> --label <name> --repo <owner/name>
        [--branch <name>] [--base <commit or empty>] [--base-date <date>]
    Turns a built site into a preview: its own browser storage, a bar naming the branch and
    commit, the nightly commit it is based on and the version, and build.json.

python tools/preview.py publish --pages <published site> --builds <folder> [--replace]
    Adds the builds to the published site and writes its index.
"""

import argparse
import html
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import nightly_version as nv  # noqa: E402

UPSTREAM = "https://github.com/ootrando/ootrr"
UPSTREAM_BRANCH = "nightly"
BASE_LABEL = "nightly"
ROOT_DIR = "prerelease"
TAG_PREFIX = "refs/tags/publish/"
SITE_LIMIT = 1_000_000_000
SITE_WARN = 900_000_000


def git(src: Path, *args: str) -> str:
    return subprocess.run(["git", "-C", str(src), *args], check=True, capture_output=True, text=True, encoding="utf-8").stdout.strip()


def slug(ref: str) -> str:
    name = ref.removeprefix("refs/heads/").removeprefix("refs/tags/")
    return re.sub(r"[^A-Za-z0-9_.-]+", "-", name).replace("..", ".").strip(".-") or "build"


def short(sha: str) -> str:
    return sha[:7]


def request(github_ref: str, asked: str, sha: str, ref_name: str) -> tuple[str, str]:
    if github_ref.startswith(TAG_PREFIX):
        m = re.fullmatch(r"[^/]+/([0-9a-f]{40})/(.+)", github_ref.removeprefix(TAG_PREFIX))
        if not m:
            sys.exit(f"a publish tag is {TAG_PREFIX}<anything unique>/<full commit>/<branch>, not {github_ref}")
        return m.group(1), m.group(2)
    if asked:
        return asked, asked
    return sha, ref_name


def has_site(src: Path, sha: str) -> bool:
    return subprocess.run(["git", "-C", str(src), "cat-file", "-e", f"{sha}:site/make.mjs"], capture_output=True).returncode == 0


def published(pages: Path, label: str, sha: str) -> bool:
    return (pages / ROOT_DIR / label / short(sha) / "build.json").is_file()


def merge_base(src: Path, sha: str, other: str) -> str:
    r = subprocess.run(["git", "-C", str(src), "merge-base", sha, other], capture_output=True, text=True, encoding="utf-8")
    return r.stdout.strip() if r.returncode == 0 else ""


def commit_date(src: Path, sha: str) -> str:
    return git(src, "log", "-1", "--format=%cI", sha) if sha else ""


def plan(src: Path, pages: Path, label: str, replace: bool, upstream: str = UPSTREAM) -> list[dict]:
    head = git(src, "rev-parse", "HEAD")
    if not has_site(src, head):
        sys.exit(f"{label} ({short(head)}) has no web build (site/make.mjs), so it cannot have a preview")
    if git(src, "rev-parse", "--is-shallow-repository") == "true":
        git(src, "fetch", "-q", "--unshallow", upstream, UPSTREAM_BRANCH)
    git(src, "fetch", "-q", upstream, UPSTREAM_BRANCH)
    base = merge_base(src, head, "FETCH_HEAD")
    wanted = [(slug(label), head)]
    if not base:
        print(f"{label} ({short(head)}) has no commit in common with upstream {UPSTREAM_BRANCH}", file=sys.stderr)
    if base and base != head:
        if has_site(src, base):
            wanted.append((BASE_LABEL, base))
        else:
            print(f"the nightly commit {short(base)} has no web build, so it gets no preview", file=sys.stderr)
    out = []
    for name, sha in wanted:
        if published(pages, name, sha) and not replace:
            print(f"{name} {short(sha)} is already published", file=sys.stderr)
        else:
            own = sha if name == BASE_LABEL else merge_base(src, sha, "FETCH_HEAD")
            branch = BASE_LABEL if name == BASE_LABEL else label.removeprefix("refs/heads/").removeprefix("refs/tags/")
            out.append({"label": name, "sha": sha, "branch": branch, "base": own, "base_date": commit_date(src, own)})
    return out


def stamp(src: Path) -> str:
    sha = git(src, "rev-parse", "HEAD")
    nv.TOML = src / "Cargo.toml"
    nv.LOCK = src / "Cargo.lock"
    version = f"{nv.next_nightly('00000000').split('-')[0]}-preview.g{short(sha)}"
    nv.set_version(version)
    return version


def replace_once(text: str, find: str, put: str, where: Path) -> str:
    if text.count(find) != 1:
        sys.exit(f"expected {find!r} exactly once in {where.name}")
    return text.replace(find, put)


def edit(path: Path, find: str, put: str, required: bool = True) -> None:
    if not required and not path.is_file():
        return
    text = path.read_text(encoding="utf-8")
    if not required and find not in text:
        return
    path.write_text(replace_once(text, find, put, path), encoding="utf-8", newline="\n")


def bar_html(info: dict) -> str:
    e = {k: html.escape(str(v)) for k, v in info.items()}
    parts = ["<b>Early access preview</b>"]
    if info["label"] == BASE_LABEL:
        parts.append(f'<span>Upstream nightly <a href="{UPSTREAM}/commit/{e["sha"]}">{short(e["sha"])}</a>, {e["date"][:10]}.</span>')
    else:
        parts.append(f'<span>Branch <b>{e["branch"]}</b> at <a href="https://github.com/{e["repo"]}/commit/{e["sha"]}">{short(e["sha"])}</a>.</span>')
        base = info.get("base")
        if base:
            parts.append(f'<span>Based on nightly <a href="{UPSTREAM}/commit/{e["base"]}">{short(e["base"])}</a>, {e["base_date"][:10]}.</span>')
        elif base is not None:
            parts.append("<span>No commit in common with upstream nightly was found, so what this is based on is unknown.</span>")
    parts.append(f'<span>OOTRR version {e["version"]}.</span>')
    parts.append("<span>Untested: use a spare save.</span>")
    parts.append('<a class="preview-all" href="../../../">All previews</a>')
    return '<div class="preview-bar" role="note">' + " ".join(parts) + "</div>"


def finish(src: Path, dist: Path, label: str, repo: str, branch: str = "", base: str | None = None, base_date: str = "") -> dict:
    sha = git(src, "rev-parse", "HEAD")
    nv.TOML = src / "Cargo.toml"
    info = {
        "label": slug(label),
        "sha": sha,
        "version": nv.current(),
        "date": git(src, "log", "-1", "--format=%cI"),
        "subject": git(src, "log", "-1", "--format=%s"),
        "repo": repo,
        "branch": branch or label,
    }
    if base is not None:
        info["base"] = base
        info["base_date"] = base_date
    e = {k: html.escape(v) for k, v in info.items()}
    for name in ("isolate.js", "preview.css"):
        shutil.copyfile(HERE / "preview" / name, dist / name)
    index = dist / "index.html"
    text = index.read_text(encoding="utf-8")
    title = re.compile(r"<title>[^<]*</title>")
    if not title.search(text):
        sys.exit("index.html has no title")
    text = title.sub(lambda _: f"<title>OOTRR {e['label']} {short(sha)}</title>", text, count=1)
    text = replace_once(text, "</head>", '<link rel="stylesheet" href="preview.css">\n<script src="isolate.js"></script>\n</head>', index)
    bar = bar_html(info)
    text = replace_once(text, "<body>", f"<body>\n{bar}", index)
    index.write_text(text, encoding="utf-8", newline="\n")
    edit(dist / "js" / "menu.js", f'href: "{UPSTREAM}"', f'href: "https://github.com/{repo}/tree/{sha}"', required=False)
    edit(dist / "js" / "store.js", 'name: "My Seed"', f'name: "ootrr-{info["version"]}"', required=False)
    (dist / "build.json").write_text(json.dumps(info, indent=2) + "\n", encoding="utf-8", newline="\n")
    return info


def read_builds(root: Path) -> list[tuple[Path, dict]]:
    return [(p.parent, json.loads(p.read_text(encoding="utf-8"))) for p in sorted(root.rglob("build.json"))]


def page(title: str, body: str, head: str = "") -> str:
    return (
        '<!doctype html>\n<html lang="en">\n<head>\n<meta charset="utf-8">\n'
        '<meta name="viewport" content="width=device-width, initial-scale=1">\n'
        f"{head}<title>{title}</title>\n"
        "<style>:root{color-scheme:light dark}body{font:15px/1.5 system-ui,sans-serif;max-width:60rem;margin:2rem auto;padding:0 1rem}"
        "table{border-collapse:collapse;width:100%}td{padding:4px 12px 4px 0;vertical-align:top;border-bottom:1px solid #8884}"
        "td:nth-child(-n+2){white-space:nowrap}</style>\n"
        f"</head>\n<body>\n{body}\n</body>\n</html>\n"
    )


def base_note(info: dict) -> str:
    base = info.get("base")
    if info["label"] == BASE_LABEL or base is None:
        return ""
    if not base:
        return ", no base on upstream nightly found"
    return f', based on nightly <a href="{UPSTREAM}/commit/{html.escape(base)}">{short(html.escape(base))}</a>'


def write_index(pages: Path) -> None:
    labels: dict[str, list[dict]] = {}
    for _, info in read_builds(pages / ROOT_DIR):
        labels.setdefault(info["label"], []).append(info)
    for builds in labels.values():
        builds.sort(key=lambda i: i["date"], reverse=True)
    order = sorted(labels, key=lambda n: labels[n][0]["date"], reverse=True)
    body = [
        "<h1>OOTRR early access previews</h1>",
        "<p>Test builds of branches that are still being worked on. Use a spare save. "
        "Each build keeps its own settings and stays at its own address.</p>",
        f"<p>The <b>{BASE_LABEL}</b> builds are the upstream commits those branches started from, for comparing old with new.</p>",
    ]
    for name in order:
        n = html.escape(name)
        body.append(f'<h2><a href="{ROOT_DIR}/{n}/">{n}</a></h2>\n<table>')
        for i in labels[name]:
            sha = short(i["sha"])
            body.append(
                f'<tr><td><a href="{ROOT_DIR}/{n}/{sha}/">{sha}</a></td><td>{html.escape(i["date"][:10])}</td>'
                f'<td>{html.escape(i["subject"])}<br><small>{html.escape(i["version"])}{base_note(i)}</small></td></tr>'
            )
        body.append("</table>")
        newest = short(labels[name][0]["sha"])
        jump = page(f"OOTRR {n}", f'<p><a href="{newest}/">The newest {n} build</a></p>', f'<meta http-equiv="refresh" content="0; url={newest}/">\n')
        (pages / ROOT_DIR / name / "index.html").write_text(jump, encoding="utf-8", newline="\n")
    (pages / "index.html").write_text(page("OOTRR early access previews", "\n".join(body)), encoding="utf-8", newline="\n")


def site_bytes(pages: Path) -> int:
    return sum(p.stat().st_size for p in pages.rglob("*") if p.is_file() and ".git" not in p.relative_to(pages).parts)


def publish(pages: Path, builds: Path, replace: bool, limit: int = SITE_LIMIT) -> list[str]:
    added = []
    for folder, info in read_builds(builds):
        name = f"{info['label']}/{short(info['sha'])}"
        dest = pages / ROOT_DIR / info["label"] / short(info["sha"])
        if dest.exists():
            if not replace:
                print(f"{name} is already published, left as it is")
                continue
            shutil.rmtree(dest)
        shutil.copytree(folder, dest)
        added.append(name)
    if not added:
        return added
    write_index(pages)
    (pages / ".nojekyll").write_text("", encoding="utf-8")
    size = site_bytes(pages)
    print(f"published {', '.join(added)}; the site is now {size / 1e6:.0f} MB of {limit / 1e6:.0f} MB")
    if size > limit:
        sys.exit("the site is over the GitHub Pages size limit: delete old builds from the pages branch, then run this again")
    if size > SITE_WARN:
        print("::warning::the preview site is close to the GitHub Pages size limit")
    return added


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name, flags in (
        ("request", ("github-ref", "asked", "sha", "ref-name")),
        ("plan", ("src", "pages", "label")),
        ("stamp", ("src",)),
        ("finish", ("src", "dist", "label", "repo")),
        ("publish", ("pages", "builds")),
    ):
        p = sub.add_parser(name)
        for f in flags:
            p.add_argument(f"--{f}", required=True, type=Path if f in ("src", "pages", "dist", "builds") else str)
        if name in ("plan", "publish"):
            p.add_argument("--replace", action="store_true")
        if name == "finish":
            p.add_argument("--branch", default="")
            p.add_argument("--base", default=None)
            p.add_argument("--base-date", default="")
    a = ap.parse_args()
    if a.cmd == "request":
        checkout, label = request(a.github_ref, a.asked, a.sha, a.ref_name)
        print(f"checkout={checkout}\nlabel={label}")
    elif a.cmd == "plan":
        print(json.dumps(plan(a.src, a.pages, a.label, a.replace), separators=(",", ":")))
    elif a.cmd == "stamp":
        stamp(a.src)
    elif a.cmd == "finish":
        finish(a.src, a.dist, a.label, a.repo, a.branch, a.base, a.base_date)
    else:
        publish(a.pages, a.builds, a.replace)


if __name__ == "__main__":
    main()

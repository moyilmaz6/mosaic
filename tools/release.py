#!/usr/bin/env python3
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
API = "https://api.github.com"
BOT = "github-actions[bot]"
BOT_EMAIL = "41898282+github-actions[bot]@users.noreply.github.com"
BRANCH = "release"
TOOLS = {
    "kiln": "Bakes Overture releases into PMTiles of Tessera tiles",
    "mosaic": "Checks a Mosaic look and renders map views from Tessera tiles",
}
TARGETS = {
    ("macos", "arm"): "aarch64-apple-darwin",
    ("macos", "intel"): "x86_64-apple-darwin",
    ("linux", "arm"): "aarch64-unknown-linux-gnu",
    ("linux", "intel"): "x86_64-unknown-linux-gnu",
}
SUBJECT = re.compile(r"^(?P<type>[a-z]+)(?:\([^)]*\))?(?P<bang>!)?: (?P<text>.+)$")
BREAKING = re.compile(r"^BREAKING[ -]CHANGE:", re.M)
BINARY_TARGET = re.compile(r'\.binaryTarget\(name: "MosaicCore", path: "[^"]*"\)')


def git(*args, check=True):
    result = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
    if check and result.returncode != 0:
        sys.exit(f"git {' '.join(args)} failed: {result.stderr.strip()}")
    return result.stdout.strip()


def git_commit(message):
    git("-c", f"user.name={BOT}", "-c", f"user.email={BOT_EMAIL}", "commit", "-a", "-m", message)


def repo():
    return os.environ["GITHUB_REPOSITORY"]


def request(method, url, token, body=None, data=None, content_type="application/json", missing_ok=False):
    if body is not None:
        data = json.dumps(body).encode()
    req = urllib.request.Request(url, data=data, method=method)
    req.add_header("Authorization", f"Bearer {token}")
    req.add_header("Accept", "application/vnd.github+json")
    req.add_header("X-GitHub-Api-Version", "2022-11-28")
    if data is not None:
        req.add_header("Content-Type", content_type)
    try:
        with urllib.request.urlopen(req) as response:
            payload = response.read()
    except urllib.error.HTTPError as error:
        if missing_ok and error.code == 404:
            return None
        sys.exit(f"{method} {url} failed: {error.code} {error.read().decode(errors='replace')}")
    return json.loads(payload) if payload else None


def gh(method, path, **kwargs):
    return request(method, f"{API}{path}", os.environ["GH_TOKEN"], **kwargs)


def read_version():
    text = (ROOT / "Cargo.toml").read_text()
    section = text.split("[workspace.package]", 1)[1]
    return re.search(r'^version = "([^"]+)"', section, re.M).group(1)


def sub_once(path, pattern, replacement, flags=re.M):
    file = ROOT / path
    text, count = re.subn(pattern, replacement, file.read_text(), count=1, flags=flags)
    if count != 1:
        sys.exit(f"{path}: version line not found")
    file.write_text(text)


def write_version(version):
    cargo = (ROOT / "Cargo.toml").read_text()
    head, tail = cargo.split("[workspace.package]", 1)
    tail, count = re.subn(r'^version = "[^"]+"', f'version = "{version}"', tail, count=1, flags=re.M)
    if count != 1:
        sys.exit("Cargo.toml: workspace version not found")
    (ROOT / "Cargo.toml").write_text(head + "[workspace.package]" + tail)

    lock = (ROOT / "Cargo.lock").read_text()
    blocks = lock.split("\n[[package]]\n")
    for i, block in enumerate(blocks[1:], 1):
        if "\nsource = " not in "\n" + block:
            blocks[i] = re.sub(r'^version = "[^"]+"', f'version = "{version}"', block, count=1, flags=re.M)
    (ROOT / "Cargo.lock").write_text("\n[[package]]\n".join(blocks))

    sub_once("sdk/kotlin/gradle.properties", r"^version=.*$", f"version={version}")
    sub_once("sdk/typescript/package.json", r'^(\s*)"version": "[^"]+"', rf'\1"version": "{version}"')
    sub_once("README.md", r"/v[\d.]+/mosaic-[\d.]+\.tgz", f"/v{version}/mosaic-{version}.tgz")
    sub_once("README.md", r"mosaic-[\d.]+\.aar", f"mosaic-{version}.aar")


def next_version(current, bump):
    major, minor, patch = (int(part) for part in current.split("."))
    if bump == "minor":
        return f"{major}.{minor + 1}.0"
    return f"{major}.{minor}.{patch + 1}"


def classify(version):
    rank = {"minor": 2, "patch": 1}
    bump = None
    subjects = []
    log = git("log", "--format=%H%x1f%s%x1f%b%x1e", f"v{version}..HEAD")
    for entry in filter(None, (e.lstrip("\n") for e in log.split("\x1e"))):
        _, subject, *rest = entry.split("\x1f")
        body = "".join(rest)
        match = SUBJECT.match(subject)
        found = None
        if match and (match["bang"] or match["type"] == "feat") or BREAKING.search(body):
            found = "minor"
        elif match and match["type"] == "fix":
            found = "patch"
        if found:
            subjects.append(subject)
            if bump is None or rank[found] > rank[bump]:
                bump = found
    return bump, subjects


def notes(subjects):
    return "\n".join(f"- {subject}" for subject in subjects)


def plan():
    version = read_version()
    if gh("GET", f"/repos/{repo()}/releases/tags/v{version}", missing_ok=True) is None:
        with open(os.environ["GITHUB_OUTPUT"], "a") as output:
            output.write("release=true\n")
        return

    bump, subjects = classify(version)
    owner = repo().split("/")[0]
    open_prs = gh("GET", f"/repos/{repo()}/pulls?state=open&head={owner}:{BRANCH}&base=main")
    if bump is None:
        for pr in open_prs:
            gh("PATCH", f"/repos/{repo()}/pulls/{pr['number']}", body={"state": "closed"})
        return

    new = next_version(version, bump)
    write_version(new)
    title = f"chore: release v{new}"
    git("checkout", "-B", BRANCH)
    git_commit(title)
    git("push", "--force", "origin", f"HEAD:refs/heads/{BRANCH}")

    body = notes(subjects)
    if open_prs:
        gh("PATCH", f"/repos/{repo()}/pulls/{open_prs[0]['number']}", body={"title": title, "body": body})
    else:
        gh("POST", f"/repos/{repo()}/pulls", body={"title": title, "head": BRANCH, "base": "main", "body": body})


def dist_files(version):
    return [
        *(f"{tool}-{version}-{target}" for tool in TOOLS for target in TARGETS.values()),
        f"MosaicCore-{version}.xcframework.zip",
        f"mosaic-{version}.tgz",
        f"mosaic-{version}.aar",
        "SHA256SUMS",
    ]


def rewrite_package_swift(version, url, checksum):
    file = ROOT / "Package.swift"
    text, count = BINARY_TARGET.subn(
        f'.binaryTarget(name: "MosaicCore", url: "{url}", checksum: "{checksum}")', file.read_text()
    )
    if count != 1:
        sys.exit("Package.swift: binaryTarget line not found")
    file.write_text(text)


def formula(tool, version, sums):
    base = f"https://github.com/{repo()}/releases/download/v{version}"

    def block(os_name, arch):
        asset = f"{tool}-{version}-{TARGETS[(os_name, arch)]}"
        return (
            f"    on_{arch} do\n"
            f'      url "{base}/{asset}"\n'
            f'      sha256 "{sums[asset]}"\n'
            f"    end\n"
        )

    def section(os_name):
        return f"  on_{os_name} do\n{block(os_name, 'arm')}{block(os_name, 'intel')}  end\n"

    return (
        f"class {tool.capitalize()} < Formula\n"
        f'  desc "{TOOLS[tool]}"\n'
        f'  homepage "https://github.com/{repo()}"\n'
        f'  version "{version}"\n\n'
        f"{section('macos')}\n{section('linux')}\n"
        "  def install\n"
        f'    bin.install Dir["{tool}-*"].first => "{tool}"\n'
        "  end\n"
        "end\n"
    )


def publish():
    version = read_version()
    tag = f"v{version}"
    dist = ROOT / "dist"
    names = dist_files(version)
    missing = [name for name in names if not (dist / name).is_file()]
    if missing:
        sys.exit(f"dist/ is missing: {', '.join(missing)}")

    zip_name = f"MosaicCore-{version}.xcframework.zip"
    checksum = hashlib.sha256((dist / zip_name).read_bytes()).hexdigest()
    url = f"https://github.com/{repo()}/releases/download/{tag}/{zip_name}"
    for old in gh("GET", f"/repos/{repo()}/releases?per_page=100"):
        if old["draft"] and old["tag_name"] == tag:
            gh("DELETE", f"/repos/{repo()}/releases/{old['id']}")
    if git("ls-remote", "--tags", "origin", f"refs/tags/{tag}"):
        git("push", "origin", f":refs/tags/{tag}")

    previous = gh("GET", f"/repos/{repo()}/releases/latest")["tag_name"].removeprefix("v")
    body = notes(classify(previous)[1])

    git("checkout", "--detach")
    rewrite_package_swift(version, url, checksum)
    git_commit(f"chore: release {tag}")
    git("tag", "-f", tag)
    git("push", "origin", f"refs/tags/{tag}")

    release = gh("POST", f"/repos/{repo()}/releases", body={"tag_name": tag, "name": tag, "body": body, "draft": True})
    upload = release["upload_url"].split("{")[0]
    for name in names:
        request(
            "POST",
            f"{upload}?name={name}",
            os.environ["GH_TOKEN"],
            data=(dist / name).read_bytes(),
            content_type="application/octet-stream",
        )
    gh("PATCH", f"/repos/{repo()}/releases/{release['id']}", body={"draft": False})

    sums = {}
    for line in (dist / "SHA256SUMS").read_text().splitlines():
        digest, name = line.split(maxsplit=1)
        sums[name.strip().lstrip("*")] = digest
    push_formulas(version, {tool: formula(tool, version, sums) for tool in TOOLS})


def push_formulas(version, formulas):
    owner = repo().split("/")[0]
    with tempfile.TemporaryDirectory() as tmp:
        key = Path(tmp) / "key"
        key.write_text(os.environ["TAP_DEPLOY_KEY"].rstrip("\n") + "\n")
        key.chmod(0o600)
        env = {
            **os.environ,
            "GIT_SSH_COMMAND": f"ssh -i {key} -o IdentitiesOnly=yes -o StrictHostKeyChecking=accept-new",
        }
        tap = Path(tmp) / "tap"
        run = lambda *args, cwd=tap: subprocess.run(
            ["git", *args], cwd=cwd, env=env, check=True, capture_output=True, text=True
        )
        try:
            run("clone", f"git@github.com:{owner}/homebrew-tap.git", str(tap), cwd=tmp)
            (tap / "Formula").mkdir(exist_ok=True)
            for tool, text in formulas.items():
                (tap / "Formula" / f"{tool}.rb").write_text(text)
                run("add", f"Formula/{tool}.rb")
            if not run("status", "--porcelain").stdout.strip():
                return
            run("-c", f"user.name={BOT}", "-c", f"user.email={BOT_EMAIL}", "commit", "-m", f"{' and '.join(formulas)} {version}")
            run("push", "origin", "HEAD")
        except subprocess.CalledProcessError as error:
            sys.exit(f"tap push failed: {error.stderr}")


def main():
    commands = {"plan": plan, "publish": publish}
    if len(sys.argv) != 2 or sys.argv[1] not in commands:
        sys.exit("usage: release.py plan|publish")
    commands[sys.argv[1]]()


if __name__ == "__main__":
    main()

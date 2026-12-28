#!/usr/bin/env python3
"""生成 GitHub Release 的发布说明，输出到标准输出。

用法：python3 .github/scripts/release_notes.py <tag>（如 v1.0.14）

模板在 .github/release-notes/template.md，结构参照 Orca 的发行版说明。
内容来源：
- 简介和亮点：.github/release-notes/<tag>.md 手写文件优先，否则自动生成
- 最近版本：src/lib.rs 的 CHANGES 和 locales/zh.yml 的文案
- 更新内容：上一标签到本标签之间的提交，按新功能、问题修复和其他分组
"""

import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
TEMPLATE = ROOT / ".github" / "release-notes" / "template.md"
HANDWRITTEN_DIR = ROOT / ".github" / "release-notes"


def run(*args: str) -> str:
    result = subprocess.run(args, cwd=ROOT, check=True, capture_output=True, text=True)
    return result.stdout.strip()


def repo_slug() -> str:
    """owner/repo：Actions 用 GITHUB_REPOSITORY，本地从 git 远端解析。"""
    slug = os.environ.get("GITHUB_REPOSITORY", "")
    if slug:
        return slug
    url = run("git", "remote", "get-url", "origin")
    match = re.search(r"github\.com[:/]([^/]+/[^/]+?)(?:\.git)?$", url)
    if not match:
        raise SystemExit(f"无法从远端地址解析仓库名：{url}")
    return match.group(1)


def version_key(version: str) -> tuple[int, ...]:
    """把 1.0.13 这样的版本号转成可比较的元组。"""
    return tuple(int(part) for part in version.split(".") if part.isdigit())


def locale_text(key: str) -> str | None:
    """读取 locales/zh.yml 里某个 key 的文案。"""
    text = (ROOT / "locales" / "zh.yml").read_text(encoding="utf-8")
    match = re.search(rf"^\s+{re.escape(key)}:\s*(.+?)\s*$", text, re.M)
    if not match:
        return None
    return match.group(1).strip().strip('"').strip("'")


def changes_list() -> list[tuple[str, str]]:
    """src/lib.rs 的 CHANGES 列表：(版本号, 文案 key)，新版本在前。"""
    text = (ROOT / "src" / "lib.rs").read_text(encoding="utf-8")
    block = re.search(r"const CHANGES: \[\(&str, &str\); \d+\] = \[(.*?)\];", text, re.S)
    if not block:
        return []
    return [
        (version, key.split(".")[-1])
        for version, key in re.findall(r'\("([\d.]+)",\s*"([^"]+)"\)', block.group(1))
    ]


def previous_tag(tag: str) -> str | None:
    try:
        return run("git", "describe", "--tags", "--abbrev=0", f"{tag}^")
    except subprocess.CalledProcessError:
        return None


def commits(prev: str | None, tag: str) -> list[tuple[str, str, str]]:
    """(短 hash, 完整 hash, 提交主题)，按时间从旧到新。"""
    rng = f"{prev}..{tag}" if prev else tag
    out = run("git", "log", "--no-merges", "--reverse", "--pretty=format:%h%x1f%H%x1f%s", rng)
    result = []
    for line in out.splitlines():
        if not line:
            continue
        short, full, subject = line.split("\x1f", 2)
        result.append((short, full, subject))
    return result


GROUPS = [
    ("新功能", ("feat",)),
    ("问题修复", ("fix",)),
    ("其他", ("ci", "chore", "style", "refactor", "docs", "test", "perf", "build")),
]


def classify(subject: str) -> str:
    match = re.match(r"([a-z]+)(?:\([^)]*\))?:", subject)
    kind = match.group(1) if match else ""
    for name, kinds in GROUPS:
        if kind in kinds:
            return name
    return "其他"


def clean_subject(subject: str) -> str:
    """去掉提交主题的类型前缀和末尾的 (v1.0.13) 版本后缀。"""
    text = re.sub(r"^[a-z]+(?:\([^)]*\))?:\s*", "", subject)
    return re.sub(r"\s*\(v[\d.]+\)\s*$", "", text).strip()


def intro(version: str, commits_list: list[tuple[str, str, str]]) -> str:
    feats = sum(1 for _, _, s in commits_list if classify(s) == "新功能")
    fixes = sum(1 for _, _, s in commits_list if classify(s) == "问题修复")
    parts = []
    if feats:
        parts.append(f"{feats} 项新功能")
    if fixes:
        parts.append(f"{fixes} 项修复")
    if not parts:
        return f"demo-nsh {version} 已发布。"
    return f"demo-nsh {version} 已发布，包含 {'、'.join(parts)}。"


def highlights(version: str, commits_list: list[tuple[str, str, str]]) -> str:
    text = locale_text("change_" + version.replace(".", ""))
    if text:
        return f"### 更新亮点\n\n- **{text}**"
    feats = [clean_subject(s) for _, _, s in commits_list if classify(s) == "新功能"]
    if feats:
        lines = [f"- **{subject}**" for subject in feats]
        return "### 更新亮点\n\n" + "\n".join(lines)
    return ""


def recent_releases(version: str, repo: str) -> str:
    current = version_key(version)
    entries = [
        (v, locale_text(key))
        for v, key in changes_list()
        if version_key(v) < current
    ]
    if not entries:
        return ""
    lines = ["### 最近版本", ""]
    for v, text in entries[:3]:
        link = f"https://github.com/{repo}/releases/tag/v{v}"
        summary = f" — {text}" if text else ""
        lines.append(f"- **[v{v}]({link})**{summary}")
    return "\n".join(lines)


def changes_block(commits_list: list[tuple[str, str, str]], repo: str) -> str:
    if not commits_list:
        return ""
    by_group: dict[str, list[tuple[str, str, str]]] = {}
    for commit in commits_list:
        by_group.setdefault(classify(commit[2]), []).append(commit)
    lines = ["### 更新内容"]
    for name, _ in GROUPS:
        group = by_group.get(name)
        if not group:
            continue
        lines.append("")
        lines.append(f"#### {name}")
        lines.append("")
        for short, full, subject in group:
            lines.append(
                f"- {clean_subject(subject)} ([{short}](https://github.com/{repo}/commit/{full}))"
            )
    return "\n".join(lines)


def full_changelog(prev: str | None, tag: str, repo: str) -> str:
    if prev:
        url = f"https://github.com/{repo}/compare/{prev}...{tag}"
        return f"**完整变更记录**：[{prev}...{tag}]({url})"
    url = f"https://github.com/{repo}/releases/tag/{tag}"
    return f"**完整变更记录**：[{tag}]({url})"


def main() -> int:
    if len(sys.argv) != 2:
        print("用法：release_notes.py <tag>", file=sys.stderr)
        return 2
    tag = sys.argv[1]
    if not tag.startswith("v"):
        print(f"标签应以 v 开头：{tag}", file=sys.stderr)
        return 2
    version = tag[1:]
    repo = repo_slug()
    prev = previous_tag(tag)
    commits_list = commits(prev, tag)

    handwritten = HANDWRITTEN_DIR / f"{tag}.md"
    if handwritten.exists():
        intro_block = handwritten.read_text(encoding="utf-8").strip()
    else:
        intro_block = intro(version, commits_list)
        extra = highlights(version, commits_list)
        if extra:
            intro_block += "\n\n" + extra

    rendered = TEMPLATE.read_text(encoding="utf-8")
    # 模板里 `---` 以上是说明文字，只保留 `# {{title}}` 开始的部分
    body_start = rendered.find("# {{title}}")
    if body_start != -1:
        rendered = rendered[body_start:]
    replacements = {
        "{{title}}": f"demo-nsh {version}",
        "{{intro}}": intro_block,
        "{{recent_releases}}": recent_releases(version, repo),
        "{{changes}}": changes_block(commits_list, repo),
        "{{full_changelog}}": full_changelog(prev, tag, repo),
    }
    for placeholder, value in replacements.items():
        rendered = rendered.replace(placeholder, value)
    # 合并多余的空行，去掉行尾空白
    lines = [line.rstrip() for line in rendered.splitlines()]
    output = re.sub(r"\n{3,}", "\n\n", "\n".join(lines)).strip()
    print(output)
    return 0


if __name__ == "__main__":
    sys.exit(main())

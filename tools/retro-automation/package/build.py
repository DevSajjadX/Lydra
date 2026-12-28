# /// script
# requires-python = ">=3.12"
# ///
"""Builds the Retro plugin folder: `uv run build.py OUT`. Skill and automation come from one commit."""
import shutil
import sys
from pathlib import Path

PACKAGE = Path(__file__).resolve().parent
AUTOMATION = PACKAGE.parent
SKILL = AUTOMATION.parent / "retro" / "skills" / "retro"
REPO = AUTOMATION.parent.parent

# The fixed list: source, place in the plugin. Nothing else goes in (never state/ or config.json).
FILES = [
    (AUTOMATION / "retro.py", "retro.py"),
    (AUTOMATION / "config.example.json", "config.example.json"),
    (AUTOMATION / "agents" / "retro-reviewer.md", "agents/retro-reviewer.md"),
    (AUTOMATION / "LICENSE.md", "LICENSE.md"),
    (AUTOMATION / "README.md", "README.md"),
    (SKILL / "SKILL.md", "skills/retro/SKILL.md"),
    (SKILL / "reviewer.md", "skills/retro/reviewer.md"),
    (REPO / "LICENSE", "skills/retro/LICENSE"),  # the skill stays MIT
    (PACKAGE / "plugin.json", ".claude-plugin/plugin.json"),
    (PACKAGE / "hooks.json", "hooks/hooks.json"),
    (PACKAGE / "retro.sh", "retro.sh"),
    (PACKAGE / "python.json", "python.json"),
]
CALLER = "The caller gives its path."
PLUGIN_PATH = "Its path is ${CLAUDE_PLUGIN_ROOT}/skills/retro/reviewer.md."


def build(out: Path) -> None:
    if out.exists() and any(out.iterdir()):
        sys.exit(f"{out} is not empty")
    for source, place in FILES:
        target = out / place
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
    agent = out / "agents" / "retro-reviewer.md"
    text = agent.read_text(encoding="utf-8")
    if text.count(CALLER) != 1:
        sys.exit(f"agents/retro-reviewer.md no longer says {CALLER!r} once")
    agent.write_text(text.replace(CALLER, PLUGIN_PATH), encoding="utf-8")
    (out / "retro.sh").chmod(0o755)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: build.py OUT")
    build(Path(sys.argv[1]).resolve())

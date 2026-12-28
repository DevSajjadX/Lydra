//! Finds the `codex` command and asks it what the window needs: signed in, and which models the plan offers.
//! Nothing here reads `~/.codex`, and no output of `codex` is logged.
use super::{claude_cli, Ctx};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use tokio::process::Command;

/// The command line tool inside the desktop app.
const IN_APP: &str = "/Applications/ChatGPT.app/Contents/Resources/codex-cli/bin/codex";

fn find(ctx: &Ctx) -> Option<PathBuf> {
    claude_cli::usual(ctx, "codex", &[".local/bin"])
        .or_else(|| Some(PathBuf::from(IN_APP)).filter(|p| ctx.system_claude && p.is_file()))
}

/// Finds `codex` and keeps `<tools>/codex` on it.
pub fn link(ctx: &Ctx) -> Option<PathBuf> {
    find(ctx).map(|found| claude_cli::keep(ctx, "codex", found))
}

async fn ask(codex: &Path, args: [&str; 2]) -> Option<(Option<i32>, Vec<u8>)> {
    let mut cmd = Command::new(codex);
    cmd.args(args);
    claude_cli::output(cmd, None, claude_cli::AUTH_LIMIT).await.ok()
}

/// The exit code of `codex login status`. Only a yes is kept, so Try again sees a new sign-in at once.
pub async fn signed_in(codex: &Path) -> Option<bool> {
    static KEPT: claude_cli::Kept<Option<bool>> = claude_cli::Kept::new();
    if let Some(value) = KEPT.get(codex) {
        return value;
    }
    let value = ask(codex, ["login", "status"]).await.and_then(|(code, _)| code.map(|c| c == 0));
    if value == Some(true) {
        KEPT.put(codex, value);
    }
    value
}

/// The models of `codex debug models` that it lists, each with the efforts Lydra offers.
fn listed(out: &[u8]) -> Option<Vec<Value>> {
    let doc: Value = serde_json::from_slice(out).ok()?;
    let models = doc["models"].as_array()?.iter().filter(|m| m["visibility"] == "list").filter_map(|m| {
        let id = m["slug"].as_str()?;
        let levels = m["supported_reasoning_levels"].as_array();
        let efforts: Vec<&str> = ["low", "medium", "high"]
            .into_iter()
            .filter(|e| levels.is_some_and(|all| all.iter().any(|l| l["effort"] == *e)))
            .collect();
        Some(json!({ "id": id, "name": m["display_name"].as_str().unwrap_or(id), "efforts": efforts }))
    });
    Some(models.collect())
}

/// None when the list cannot be read.
pub async fn models(codex: &Path) -> Option<Vec<Value>> {
    static KEPT: claude_cli::Kept<Option<Vec<Value>>> = claude_cli::Kept::new();
    if let Some(value) = KEPT.get(codex) {
        return value;
    }
    let value = match ask(codex, ["debug", "models"]).await {
        Some((Some(0), out)) => listed(&out),
        _ => None,
    };
    if value.is_some() {
        KEPT.put(codex, value.clone());
    }
    value
}

/// The slug `sol` means now: the highest version of `gpt-<version>-sol`, compared number by number.
pub fn sol(models: &[Value]) -> Option<&str> {
    let version = |id: &str| -> Option<Vec<u64>> {
        id.strip_prefix("gpt-")?.strip_suffix("-sol")?.split('.').map(|n| n.parse().ok()).collect()
    };
    models.iter().filter_map(|m| m["id"].as_str()).filter_map(|id| Some((version(id)?, id))).max().map(|m| m.1)
}

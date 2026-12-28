//! Reads the tool list and downloads a package. The list only says where things are: a package counts when Lydra's
//! own update key signed it and the name and version inside it are the asked ones. Sends nothing about the user.
use super::plugin::kind;
use super::Ctx;
use base64::{prelude::BASE64_STANDARD, Engine};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

const LIST_MAX: usize = 256 << 10;
const PACKAGE_MAX: usize = 20 << 20;
const PYTHON_MAX: usize = 80 << 20;
/// Unpacked, so a small archive cannot fill the disk.
const UNPACKED_MAX: u64 = 600 << 20;

/// Where the tool list is, and the key that signs the packages.
pub struct Source {
    /// The folder of `tools.json`. Every download is a file in it.
    pub base: String,
    /// Lydra's update key, as `tauri.conf.json` holds it.
    pub key: String,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub version: Version,
    min_lydra: Version,
    url: String,
    signature: String,
}

pub type List = BTreeMap<String, Entry>;

#[derive(Deserialize)]
struct Python {
    id: String,
    files: BTreeMap<String, Build>,
}

#[derive(Deserialize)]
struct Build {
    sha256: String,
}

fn offline(what: &str) -> String {
    format!("Lydra could not download {what}. Check your connection, then try again.")
}

fn refused(what: &str) -> String {
    format!("The download of {what} is not the one Lydra expects, so nothing was installed.")
}

async fn get(url: &str, max: usize, what: &str) -> Result<Vec<u8>, String> {
    hub::tls::init();
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        // Between two pieces, so a slow connection may take as long as it needs.
        .read_timeout(Duration::from_secs(30))
        .https_only(!cfg!(debug_assertions))
        .user_agent("Lydra")
        .build()
        .map_err(|_| offline(what))?;
    let mut answer = client.get(url).send().await.and_then(|r| r.error_for_status()).map_err(|_| offline(what))?;
    let mut out = vec![];
    while let Some(piece) = answer.chunk().await.map_err(|_| offline(what))? {
        if out.len() + piece.len() > max {
            return Err(refused(what));
        }
        out.extend_from_slice(&piece);
    }
    Ok(out)
}

/// An entry this version cannot read is left out, so a new kind of entry never hides the others.
pub async fn list(source: &Source) -> Result<List, String> {
    let what = "the list of tools";
    let bytes = get(&format!("{}/tools.json", source.base), LIST_MAX, what).await?;
    let mut doc: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| refused(what))?;
    let tools: BTreeMap<String, serde_json::Value> = serde_json::from_value(doc.get_mut("tools").map(serde_json::Value::take).unwrap_or_default()).map_err(|_| refused(what))?;
    Ok(tools.into_iter().filter_map(|(name, entry)| Some((name, serde_json::from_value(entry).ok()?))).collect())
}

/// The listed version, when this Lydra can use it and it is higher than `have`.
pub fn newer<'a>(list: &'a List, tool: &str, have: Option<&str>, app: &Version) -> Option<&'a Entry> {
    let entry = list.get(tool).filter(|e| e.min_lydra <= *app)?;
    match have {
        None => Some(entry),
        // An installed version that is not a number is somebody's own build.
        Some(have) => Version::parse(have).is_ok_and(|have| entry.version > have).then_some(entry),
    }
}

fn signed(bytes: &[u8], signature: &str, key: &str) -> Option<()> {
    let text = |b64: &str| String::from_utf8(BASE64_STANDARD.decode(b64.trim()).ok()?).ok();
    let key = minisign_verify::PublicKey::decode(&text(key)?).ok()?;
    let signature = minisign_verify::Signature::decode(&text(signature)?).ok()?;
    key.verify(bytes, &signature, true).ok()
}

/// Unpacks into the new folder `to`. Every path stays inside it; `links`: symbolic links are allowed.
fn unpack(bytes: &[u8], to: &Path, links: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes).take(UNPACKED_MAX));
    for entry in archive.entries()? {
        let mut entry = entry?;
        let kind = entry.header().entry_type();
        if kind.is_pax_global_extensions() {
            continue;
        }
        let inside = entry.path()?.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
        if !(inside && (kind.is_file() || kind.is_dir() || (links && (kind.is_symlink() || kind.is_hard_link())))) || !entry.unpack_in(to)? {
            return Err(std::io::Error::other("an entry leaves its folder"));
        }
    }
    Ok(())
}

/// Checks the signature, unpacks into the new folder `to`, then checks the name and version inside. Returns the
/// package's own folder.
pub fn open(bytes: &[u8], entry: &Entry, tool: &str, key: &str, to: &Path) -> Option<PathBuf> {
    signed(bytes, &entry.signature, key)?;
    unpack(bytes, to, false).ok()?;
    let folder = to.join(tool);
    let manifest = std::fs::read(folder.join(".claude-plugin/plugin.json")).ok()?;
    let manifest: serde_json::Value = serde_json::from_slice(&manifest).ok()?;
    (manifest["name"] == tool && manifest["version"] == entry.version.to_string()).then_some(folder)
}

/// An empty place under `<tools>`, on the same disk as where the files go. One change runs at a time, so what is
/// there is left over.
fn fresh(ctx: &Ctx) -> Result<PathBuf, String> {
    let dir = ctx.tools.join(".download");
    let fail = |e: std::io::Error| format!("Lydra could not make its folder ({}).", kind(&e));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(fail)?;
    }
    std::fs::create_dir_all(&dir).map_err(fail)?;
    Ok(dir)
}

async fn blocking<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|_| "Lydra could not unpack a download.".into())
}

/// Downloads and checks one package. The folder is the caller's to move away.
pub async fn package(ctx: &Ctx, tool: &'static str, name: &str, entry: &Entry) -> Result<PathBuf, String> {
    if !entry.url.strip_prefix(&ctx.source.base).is_some_and(|rest| rest.starts_with('/')) {
        return Err(refused(name));
    }
    let bytes = get(&entry.url, PACKAGE_MAX, name).await?;
    let dir = fresh(ctx)?;
    let (entry, key) = (entry.clone(), ctx.source.key.clone());
    blocking(move || open(&bytes, &entry, tool, &key, &dir)).await?.ok_or_else(|| refused(name))
}

/// The Python a Retro package names, by checksum: the package's signature covers it. Downloaded once per version.
pub async fn python(ctx: &Ctx, package: &Path) -> Result<(), String> {
    const NAME: &str = "Retro";
    let python = python_of(package).ok_or_else(|| refused(NAME))?;
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x86_64" };
    let system = format!("{}-{arch}", std::env::consts::OS);
    let build = python.files.get(&system).ok_or("Retro does not run on this kind of computer yet.")?;
    let target = ctx.tools.join("python").join(format!("{}-{arch}", python.id));
    if target.join("bin/python3").exists() {
        return Ok(());
    }
    let bytes = get(&format!("{}/python-{}-{system}.tar.gz", ctx.source.base, python.id), PYTHON_MAX, NAME).await?;
    let sum: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
    if sum != build.sha256 {
        return Err(refused(NAME));
    }
    let dir = ctx.tools.join(".python");
    blocking(move || {
        let _ = std::fs::remove_dir_all(&dir);
        unpack(&bytes, &dir, true)?;
        std::fs::create_dir_all(target.parent().unwrap_or(&target))?;
        // A folder without a working `python3` is a broken one.
        let _ = std::fs::remove_dir_all(&target);
        std::fs::rename(dir.join("python"), &target)?;
        std::fs::remove_dir_all(&dir)
    })
    .await?
    .map_err(|e| format!("Lydra could not install Retro ({}).", kind(&e)))
}

fn python_of(package: &Path) -> Option<Python> {
    let python: Python = serde_json::from_slice(&std::fs::read(package.join("python.json")).ok()?).ok()?;
    let plain = python.id.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c));
    (plain && !python.id.starts_with('.')).then_some(python)
}

/// Deletes each Python that none of `packages` names.
pub fn prune_python(ctx: &Ctx, packages: &[PathBuf]) {
    let used: Vec<String> = packages.iter().filter_map(|p| python_of(p)).map(|p| format!("{}-", p.id)).collect();
    if used.is_empty() {
        return;
    }
    for entry in std::fs::read_dir(ctx.tools.join("python")).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !used.iter().any(|id| name.starts_with(id)) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `retro` 1.0.0 with nothing but its manifest, signed with a key made for this test.
    const PACKAGE: &str = "H4sIABPGMmsAAytKLSnK19dLzkksTUnVLcgpTc/M04dQelnF+XkMVAAGBgZmJiYKIBoI0GkgMDFSMDQ1NjQxNTE2MDJWMAByTI0ZFAyoYTkhUFpcklgEdAql5qB7boiAaqW8xNxUJSulIlBCUNJRKkstKs7MzwOKGOoZ6Bko1Q60C0fBKBgFo2AU0AIAANX7bUEACAAA";
    const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVUSmFEeGpIczZpUnVpK1FuTU1WSlZLUStEcmlCOUoxMmNlU2wxR2tHTldTcUsrWC9GcXYzVVpYZHVqSVI4NEdOb0dEV3dMOWJBZWhQME9GTzkxSjJCaUduZlhmU3QzNkE0PQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk4NDg5NjIwCWZpbGU6cC50YXIuZ3oJdmVyc2lvbjoxLjAuMApRb0ZmVGxxVzg4akxqMGpEMUlDRW9CRTk2TXJyRVh4T1dxdXl4VDJydzR6d0xZSGZIVmxJMmJuWnIrZkFKNUhockhnMjloUU1LNVZMYnJYaUo1YTZEUT09Cg==";
    const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDQ2QTJDRTFFNjMzQzY4QzkKUldUSmFEeGpIczZpUm1CTFVDL1ZCd0ROcUNuWCt6bHJwdVhBMkxZQTNNMkVYeWh4ajJBK2N4YmMK";

    #[test]
    fn only_a_signed_package_with_the_asked_name_and_a_higher_version_counts() {
        let bytes = BASE64_STANDARD.decode(PACKAGE).unwrap();
        let entry = |version: &str| Entry { version: version.parse().unwrap(), min_lydra: Version::new(0, 8, 0), url: String::new(), signature: SIGNATURE.into() };
        let dir = std::env::temp_dir().join(format!("lydra-fetch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut n = 0;
        let mut opens = |bytes: &[u8], version: &str, tool: &str| {
            n += 1;
            open(bytes, &entry(version), tool, KEY, &dir.join(n.to_string())).is_some()
        };
        assert!(opens(&bytes, "1.0.0", "retro"));
        let mut changed = bytes.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(!opens(&changed, "1.0.0", "retro"));
        assert!(!opens(&bytes, "1.0.0", "lydra-band"));
        assert!(!opens(&bytes, "1.0.1", "retro"));
        std::fs::remove_dir_all(&dir).unwrap();

        let list = List::from([("retro".into(), entry("1.0.0"))]);
        let offered = |have, app: &str| newer(&list, "retro", have, &app.parse().unwrap()).is_some();
        assert!(offered(None, "0.8.0") && offered(Some("0.9.0"), "0.8.0"));
        assert!(!offered(Some("1.0.0"), "0.8.0") && !offered(Some("1.1.0"), "0.8.0") && !offered(None, "0.7.0"));
    }
}

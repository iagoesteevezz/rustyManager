//! New versions, from the releases of this repository and from nowhere else. The program puts the new one in its own
//! place, so its shortcut and its start with Windows keep working.
use crate::{files, http, pages::REPOSITORY, sys};
use serde_json::Value;
use std::{fs, io::{self, Write}, path::{Path, PathBuf}};

/// A version newer than this one.
#[derive(Clone, PartialEq, Debug)]
pub struct Release {
    pub version: String,
    /// On github.com.
    path: String,
    sha256: String,
}

#[cfg(test)]
impl Release {
    pub fn sample() -> Self {
        Self { version: "10.20.30".into(), path: String::new(), sha256: String::new() }
    }
}

const MOST: usize = 64 << 20;
/// The processor this program is for, as the files of a release name it.
const ARCH: &str = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };

/// `v1.2.3` as numbers; `None` for anything else, such as a version for testing.
pub fn numbers(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.').map(|n| n.parse().ok());
    let all = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(all)
}

/// What GitHub says about the latest release: `Ok(None)` if it is not newer than `current`.
fn judge(answer: &str, current: &str) -> Result<Option<Release>, String> {
    let v: Value = serde_json::from_str(answer).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().unwrap_or_default();
    let (Some(new), Some(now)) = (numbers(tag), numbers(current)) else { return Err(format!("version {tag:?}")) };
    if new <= now {
        return Ok(None);
    }
    let version = tag.trim_start_matches('v').to_string();
    let name = format!("RustyManager-{version}-{ARCH}.exe");
    let file = v["assets"].as_array().into_iter().flatten().find(|a| a["name"] == name.as_str()).ok_or(format!("{name} is not there"))?;
    let path = format!("{}/releases/download/{tag}/{name}", REPOSITORY.trim_start_matches("https://github.com"));
    let sha256 = file["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|d| d.len() == 64).ok_or("no SHA-256")?;
    Ok(Some(Release { version, path, sha256: sha256.to_ascii_lowercase() }))
}

/// Asks GitHub. Blocks.
pub fn check() -> Result<Option<Release>, String> {
    let path = REPOSITORY.replace("https://github.com", "/repos") + "/releases/latest";
    let answer = http::get("api.github.com", &path, 1 << 20).map_err(|e| e.to_string())?;
    judge(&String::from_utf8_lossy(&answer), env!("CARGO_PKG_VERSION"))
}

/// The argument of the process that only asks.
pub const ASK: &str = "--new-version";

/// What that process does: prints the newer version, if there is one.
pub fn answer() -> i32 {
    match check() {
        Ok(new) => {
            let _ = write!(io::stdout(), "{}", new.map_or_else(String::new, |n| n.version));
            0
        }
        Err(_) => 1,
    }
}

/// Asks from another process, as what Windows loads for HTTPS stays in memory: over 1 MB. `Err` if there was no answer. Blocks.
pub fn ask() -> io::Result<Option<String>> {
    let done = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg(ASK).output())?;
    told(done.status.success(), &done.stdout)
}

fn told(answered: bool, version: &[u8]) -> io::Result<Option<String>> {
    let version = String::from_utf8_lossy(version);
    if answered { Ok(numbers(&version).map(|_| version.into_owned())) } else { Err(io::Error::other("no answer")) }
}

/// Downloads it and puts it in the place of `exe`, which may be running. Blocks.
pub fn install(new: &Release, exe: &Path) -> Result<(), String> {
    let data = http::get("github.com", &new.path, MOST).map_err(|e| e.to_string())?;
    replace(&data, &new.sha256, exe).map_err(|e| e.to_string())
}

fn beside(exe: &Path, end: &str) -> PathBuf {
    exe.with_added_extension(end)
}

/// Windows does not let a running program be written, but it can be renamed.
fn replace(data: &[u8], sha256: &str, exe: &Path) -> io::Result<()> {
    let (new, old) = (beside(exe, "new"), beside(exe, "old"));
    let done = (|| {
        fs::write(&new, data)?;
        let hash: String = files::hash(&new, u64::MAX, &Default::default()).unwrap_or_default().iter().map(|b| format!("{b:02x}")).collect();
        if hash != sha256 {
            return Err(io::Error::other("the download is not the published file"));
        }
        // From an update before this one.
        let _ = fs::remove_file(&old);
        fs::rename(exe, &old)?;
        // The old one goes back rather than leaving none.
        fs::rename(&new, exe).inspect_err(|_| sys::log_err("put the program back", fs::rename(&old, exe)))
    })();
    let _ = fs::remove_file(new);
    done
}

/// Deletes the version before this one, once nobody runs it.
pub fn clean(exe: &Path) {
    let _ = fs::remove_file(beside(exe, "old"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_only_a_newer_version_of_this_program() {
        let digest = format!("sha256:{}", "AB".repeat(32));
        let answer = |tag: &str, name: &str, digest: &str| format!(r#"{{"tag_name": "{tag}", "assets": [{{"name": "notes.txt"}}, {{"name": "{name}", "digest": "{digest}", "browser_download_url": "https://example.com/x"}}]}}"#);
        let name = &*format!("RustyManager-0.10.0-{ARCH}.exe");
        let other = if ARCH == "x64" { "RustyManager-0.10.0-arm64.exe" } else { "RustyManager-0.10.0-x64.exe" };
        let found = judge(&answer("v0.10.0", name, &digest), "0.9.1").unwrap().unwrap();
        // Built here: where the answer points to is never followed.
        assert_eq!(found, Release { version: "0.10.0".into(), path: format!("/iagoesteevezz/rustyManager/releases/download/v0.10.0/{name}"), sha256: "ab".repeat(32) });
        for current in ["0.10.0", "0.10.1", "1.0.0"] {
            assert_eq!(judge(&answer("v0.10.0", name, &digest), current), Ok(None));
        }
        for (tag, name, digest) in [("v0.10.0", other, &*digest), ("v0.10.0", name, ""), ("latest", name, &*digest), ("v0.10.0/..", name, &*digest)] {
            assert!(judge(&answer(tag, name, digest), "0.9.1").is_err(), "{tag} {name} {digest}");
        }
        assert!(judge(r#"{"message": "rate limit"}"#, "0.9.1").is_err());
    }

    #[test]
    fn the_other_process_tells_a_version_nothing_or_no_answer() {
        assert_eq!(told(true, b"0.10.0").unwrap(), Some("0.10.0".into()));
        assert_eq!(told(true, b"").unwrap(), None);
        assert!(told(false, b"").is_err());
    }

    #[test]
    fn a_program_in_use_is_replaced_and_a_bad_download_changes_nothing() {
        let dir = sys::test_dir("update");
        let exe = dir.join("Sample 1.exe");
        // One that waits: Windows does not let it be written meanwhile.
        fs::copy(Path::new(&std::env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe"), &exe).unwrap();
        let before = fs::read(&exe).unwrap();
        let mut running = std::process::Command::new(&exe).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn().unwrap();
        assert!(fs::write(&exe, "new").is_err());
        assert!(replace(b"new", &"0".repeat(64), &exe).is_err());
        assert!(fs::read(&exe).unwrap() == before && fs::read_dir(&dir).unwrap().count() == 1);
        // SHA-256 of "new".
        let done = replace(b"new", "11507a0e2f5e69d5dfa40a62a1bd7b6ee57e6bcd85c67c9b8431b36fff21c437", &exe);
        let after = fs::read(&exe).unwrap();
        drop(running.stdin.take());
        running.wait().unwrap();
        done.unwrap();
        assert_eq!(after, b"new");
        clean(&exe);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::remove_dir_all(dir).unwrap();
    }
}

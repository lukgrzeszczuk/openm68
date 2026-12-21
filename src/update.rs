//! Updates: the signed file that describes the latest release, and replacing the program's
//! files. Nothing here uses the network; see `docs/updates.md` for the whole process.

use ed25519_compact::{KeyPair, PublicKey, Seed, Signature};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fmt, fs, io, thread};

/// Releases are signed with the private half of this key, which is not kept on GitHub.
/// The environment variable is only for building test versions with another key.
pub const PUBLIC_KEY: &str = match option_env!("OPENM68_TEST_UPDATE_KEY") {
    Some(key) => key,
    None => "0506590a1a4fdd53193602da9fe6089758ea268ceb0ecc0ba27de1726b0986e5",
};

/// The file attached to each release, next to the zip.
pub const FILE_NAME: &str = "openm68-update.txt";
const HEADER: &str = "openm68-update 1";
const SIGNATURE: &str = "signature=";
/// Far more than a release needs; stops a wrong file from filling the memory.
pub const MAX_ZIP: u64 = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u32, u32, u32);

impl Version {
    /// Reads "1.2.3". Anything else, including "1.2.3-beta", is refused.
    pub fn parse(text: &str) -> Option<Version> {
        let mut parts = text.split('.').map(|p| {
            let digits = !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
            digits.then(|| p.parse::<u32>().ok()).flatten()
        });
        let version = Version(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(version)
    }

    pub fn current() -> Version {
        Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version(0, 0, 0))
    }

    /// The name of the zip without ".zip", which is also the name of the folder in it.
    pub fn package(&self) -> String {
        format!("openm68-{self}-windows-x64")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// A release, as described by its signed file.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub size: u64,
    sha256: String,
}

impl Release {
    pub fn describe(version: Version, zip: &[u8]) -> Release {
        Release { version, size: zip.len() as u64, sha256: hex(&Sha256::digest(zip)) }
    }

    pub fn matches(&self, zip: &[u8]) -> bool {
        *self == Release::describe(self.version, zip)
    }

    /// Writes the signed file. `seed` is the private key.
    pub fn sign(&self, seed: &str) -> Result<String, String> {
        let body = format!("{HEADER}\nversion={}\nsize={}\nsha256={}\n", self.version, self.size, self.sha256);
        let signature = key_pair(seed)?.sk.sign(body.as_bytes(), None);
        Ok(format!("{body}{SIGNATURE}{}\n", hex(&signature[..])))
    }

    /// Reads the signed file. Nothing in it is used unless the signature is right.
    pub fn open(text: &str, public_key: &str) -> Result<Release, String> {
        let bad = || "The update information is damaged or was not signed by OpenM68.".to_string();
        let start = text.find(SIGNATURE).ok_or_else(bad)?;
        let (body, signature) = text.split_at(start);
        let signature: [u8; 64] = unhex(signature[SIGNATURE.len()..].trim_end()).ok_or_else(bad)?;
        let key = PublicKey::new(unhex(public_key).ok_or_else(bad)?);
        key.verify(body.as_bytes(), &Signature::new(signature)).map_err(|_| bad())?;

        let mut lines = body.lines();
        if lines.next() != Some(HEADER) {
            return Err("This version of OpenM68 is too old to read the update information.".into());
        }
        let mut value = |key: &str| lines.next()?.strip_prefix(key)?.strip_prefix('=');
        let release = (|| {
            Some(Release {
                version: Version::parse(value("version")?)?,
                size: value("size")?.parse().ok().filter(|s| *s <= MAX_ZIP)?,
                sha256: value("sha256")?.to_string(),
            })
        })();
        release.ok_or_else(bad)
    }
}

fn key_pair(seed: &str) -> Result<KeyPair, String> {
    let seed: [u8; 32] = unhex(seed.trim()).ok_or("The private key is damaged.")?;
    Ok(KeyPair::from_seed(Seed::new(seed)))
}

/// The public key that belongs to a private key.
pub fn public_key(seed: &str) -> Result<String, String> {
    Ok(hex(&key_pair(seed)?.pk[..]))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// Files that were replaced, so that they can be put back.
#[derive(Debug)]
pub struct Swap {
    /// Where each file belongs, where the new one came from and where the old one went.
    done: Vec<(PathBuf, PathBuf, Option<PathBuf>)>,
}

/// Moves every file in `new` into `target`, keeping replaced files in `old`. All three must be
/// on one drive. Windows allows moving a program that is running, though not deleting it.
/// `program` is what the user's openm68.exe is called. After an error everything is back.
pub fn swap(new: &Path, target: &Path, old: &Path, program: &str) -> Result<Swap, String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(new).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.file_type().is_ok_and(|t| t.is_file()) {
            files.push(entry.file_name());
        }
    }
    // The app itself goes last, so that it is missing for as short a time as possible.
    files.sort_by_key(|name| (name == "openm68.exe", name.clone()));
    if files.last().is_none_or(|name| name != "openm68.exe") {
        return Err("The update does not contain the app.".into());
    }
    fs::create_dir_all(old).map_err(|e| e.to_string())?;
    let mut swap = Swap { done: Vec::new() };
    for name in files {
        let source = new.join(&name);
        let place = if name == "openm68.exe" { target.join(program) } else { target.join(&name) };
        let result = (|| {
            let kept = place.exists().then(|| old.join(&name));
            if let Some(kept) = &kept {
                rename(&place, kept)?;
            }
            if let Err(error) = rename(&source, &place) {
                if let Some(kept) = &kept {
                    let _ = rename(kept, &place);
                }
                return Err(error);
            }
            Ok(kept)
        })();
        match result {
            Ok(kept) => swap.done.push((place, source, kept)),
            Err(error) => {
                swap.undo()?;
                return Err(format!("{} could not be replaced: {error}", name.to_string_lossy()));
            }
        }
    }
    Ok(swap)
}

impl Swap {
    pub fn undo(self) -> Result<(), String> {
        let mut failed = Vec::new();
        for (place, source, kept) in self.done.into_iter().rev() {
            let result = rename(&place, &source).and_then(|_| match &kept {
                Some(kept) => rename(kept, &place),
                None => Ok(()),
            });
            if result.is_err() {
                failed.push(place.display().to_string());
            }
        }
        if failed.is_empty() {
            return Ok(());
        }
        Err(format!("These files could not be put back, so download OpenM68 again: {}", failed.join(", ")))
    }
}

/// Virus scanners often hold new files for a moment, so a failure is retried.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let mut result = fs::rename(from, to);
    for _ in 0..8 {
        if result.is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(150));
        result = fs::rename(from, to);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: &str = "0707070707070707070707070707070707070707070707070707070707070707";

    fn signed() -> (Release, String, String) {
        let release = Release::describe(Version(1, 20, 3), b"zip");
        let text = release.sign(SEED).unwrap();
        (release, text, public_key(SEED).unwrap())
    }

    #[test]
    fn versions_compare_as_numbers() {
        let v = |t| Version::parse(t).unwrap();
        assert!(v("0.10.0") > v("0.9.9"));
        assert!(v("1.0.0") > v("0.99.99"));
        assert_eq!(v("0.3.0").to_string(), "0.3.0");
        for bad in ["", "1.2", "1.2.3.4", "1.2.3-beta", "v1.2.3", "1.+2.3", "1..3"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
        assert!(Version::current() > Version(0, 0, 0));
    }

    #[test]
    fn signed_file_round_trips() {
        let (release, text, key) = signed();
        assert_eq!(Release::open(&text, &key), Ok(release.clone()));
        assert!(release.matches(b"zip"));
        assert!(!release.matches(b"zap"));
        assert!(!release.matches(b"zip "));
    }

    #[test]
    fn changed_or_unsigned_files_are_refused() {
        let (_, text, key) = signed();
        let body = &text[..text.find(SIGNATURE).unwrap()];
        for bad in [
            text.replace("1.20.3", "1.20.4"),
            text.replace("size=3", "size=4"),
            text.replace('\n', "\r\n"),
            format!("{text}version=9.9.9\n"),
            format!("version=9.9.9\n{text}"),
            body.to_string(),
            format!("{body}signature="),
            format!("{body}signature={}\n", "0".repeat(128)),
            String::new(),
        ] {
            assert!(Release::open(&bad, &key).is_err(), "{bad}");
        }
        let other = public_key(&"08".repeat(32)).unwrap();
        assert!(Release::open(&text, &other).is_err());
    }

    #[test]
    fn built_in_key_is_valid() {
        assert!(unhex::<32>(PUBLIC_KEY).is_some());
    }

    /// An installed old version and an unpacked new one, in a folder of its own.
    fn folders(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("openm68-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        for (file, text) in [
            ("app/my.exe", "old"),
            ("app/LICENSE", "old"),
            ("app/notes.txt", "mine"),
            ("new/openm68.exe", "new"),
            ("new/LICENSE", "new"),
            ("new/extra.exe", "new"),
        ] {
            let path = root.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        root
    }

    fn contents(root: &Path) -> Vec<(String, String)> {
        let mut files: Vec<_> = fs::read_dir(root.join("app"))
            .unwrap()
            .map(|e| e.unwrap())
            .map(|e| (e.file_name().into_string().unwrap(), fs::read_to_string(e.path()).unwrap_or_default()))
            .collect();
        files.sort();
        files
    }

    #[test]
    fn swap_replaces_files_and_undo_puts_them_back() {
        let root = folders("swap");
        let before = contents(&root);
        let swap = swap(&root.join("new"), &root.join("app"), &root.join("old"), "my.exe").unwrap();
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            contents(&root),
            [pair("LICENSE", "new"), pair("extra.exe", "new"), pair("my.exe", "new"), pair("notes.txt", "mine")]
        );
        swap.undo().unwrap();
        assert_eq!(contents(&root), before);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_swap_changes_nothing() {
        let root = folders("failed");
        let before = contents(&root);
        // The old app cannot be moved away, because a folder is in the way.
        fs::create_dir_all(root.join("old/openm68.exe/x")).unwrap();
        assert!(swap(&root.join("new"), &root.join("app"), &root.join("old"), "my.exe").is_err());
        assert_eq!(contents(&root), before);
        // A package without the app is refused before anything is moved.
        fs::remove_file(root.join("new/openm68.exe")).unwrap();
        assert!(swap(&root.join("new"), &root.join("app"), &root.join("old"), "my.exe").is_err());
        assert_eq!(contents(&root), before);
        fs::remove_dir_all(root).unwrap();
    }
}

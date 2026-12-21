//! Reading and writing a file whose loss would cost the user work.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;

/// Tries a few times, because another program, such as a virus scanner, can hold a file for a
/// moment. A missing file is not tried again.
fn patiently<T>(mut action: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for _ in 0..3 {
        match action() {
            Err(e) if e.kind() != io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(30)),
            result => return result,
        }
    }
    action()
}

/// Reads a file, or gives `None` if there is none. Any other failure is an error, so that it is
/// not mistaken for an empty file.
pub fn read(path: &Path) -> io::Result<Option<String>> {
    match patiently(|| fs::read(path)) {
        // Damaged text is still read, because its good lines can be used.
        Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Replaces a file in one step: if this fails or is cut short, the old one is still complete.
pub fn write(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    // The tray and the window may write at the same time, so each has its own new file.
    let new = path.with_extension(format!("new{}", std::process::id()));
    let result = (|| {
        let mut file = File::create(&new)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        drop(file);
        patiently(|| fs::rename(&new, path))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&new);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("openm68-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn writes_and_replaces() {
        let folder = folder("replace");
        let path = folder.join("a.txt");
        assert_eq!(read(&path).unwrap(), None);
        write(&path, "one").unwrap();
        write(&path, "two").unwrap();
        assert_eq!(read(&path).unwrap().as_deref(), Some("two"));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1, "nothing else is left behind");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_failed_write_keeps_the_old_file() {
        let folder = folder("failed");
        let path = folder.join("a.txt");
        write(&path, "old").unwrap();
        // A folder with the name of the new file stops the write.
        let blocker = path.with_extension(format!("new{}", std::process::id()));
        fs::create_dir(&blocker).unwrap();
        assert!(write(&path, "new").is_err());
        assert_eq!(read(&path).unwrap().as_deref(), Some("old"));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn unreadable_is_not_missing() {
        let folder = folder("unreadable");
        fs::create_dir_all(&folder).unwrap();
        assert!(read(&folder).is_err());
        fs::write(folder.join("b.txt"), b"enabled=0\n\xff\n").unwrap();
        assert!(read(&folder.join("b.txt")).unwrap().unwrap().starts_with("enabled=0\n"));
        fs::remove_dir_all(folder).unwrap();
    }
}

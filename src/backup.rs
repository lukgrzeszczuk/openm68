//! Keeps the settings the mouse had before this app first changed it.

use crate::protocol::{Settings, Stage};
use std::{fs, io, path::PathBuf};

/// Where the app keeps its files. M68_DATA_DIR lets tests use another folder.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("M68_DATA_DIR") {
        return Some(PathBuf::from(dir));
    }
    let appdata = PathBuf::from(std::env::var_os("APPDATA")?);
    let dir = appdata.join("openm68");
    // Early test builds were called M68 Control; keep their backup.
    let old = appdata.join("m68-control");
    if !dir.exists() && old.is_dir() {
        let _ = fs::rename(&old, &dir);
    }
    Some(dir)
}

fn file() -> Result<PathBuf, String> {
    let dir = data_dir().ok_or("Could not find a folder for the backup.")?;
    Ok(dir.join("original-settings.txt"))
}

pub fn exists() -> bool {
    file().is_ok_and(|f| f.exists())
}

/// Saves the settings unless a backup already exists, so the original is never replaced.
pub fn save_once(settings: &Settings) -> Result<(), String> {
    let path = file()?;
    if path.exists() {
        return Ok(());
    }
    let write = || -> io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        // Rename last, so an interrupted save cannot leave half a backup.
        let temp = path.with_extension("tmp");
        fs::write(&temp, to_text(settings))?;
        fs::rename(&temp, &path)
    };
    write().map_err(|e| format!("Nothing was changed because the backup could not be saved: {e}"))
}

pub fn load() -> Result<Settings, String> {
    let text = fs::read_to_string(file()?).map_err(|e| format!("Could not read the backup: {e}"))?;
    from_text(&text).ok_or_else(|| "The backup file is damaged.".into())
}

pub fn to_text(s: &Settings) -> String {
    let stages: Vec<String> = s.stages.iter().map(|s| format!("{}x{}", s.x, s.y)).collect();
    format!(
        "stages={}\nactive={}\nrate={}\nscroll_acceleration={}\nmotion_sync={}\n",
        stages.join(","),
        s.active,
        s.rate,
        s.scroll_acceleration as u8,
        s.motion_sync as u8
    )
}

pub fn from_text(text: &str) -> Option<Settings> {
    let get = |key: &str| {
        text.lines()
            .filter_map(|l| l.split_once('='))
            .find(|(k, _)| k.trim() == key)
            .map(|(_, v)| v.trim())
    };
    let stages = get("stages")?
        .split(',')
        .map(|s| {
            let (x, y) = s.split_once('x')?;
            Some(Stage { x: x.parse().ok()?, y: y.parse().ok()? })
        })
        .collect::<Option<Vec<_>>>()?;
    let flag = |value: &str| match value {
        "0" => Some(false),
        "1" => Some(true),
        _ => None,
    };
    let settings = Settings {
        stages,
        active: get("active")?.parse().ok()?,
        rate: get("rate")?.parse().ok()?,
        scroll_acceleration: flag(get("scroll_acceleration")?)?,
        // Backups saved by OpenM68 0.1 have no MotionSync line: it was then always at
        // the mouse's default, on, unless changed with the mouse's own buttons.
        motion_sync: match get("motion_sync") {
            Some(value) => flag(value)?,
            None => true,
        },
    };
    settings.check().ok()?;
    Some(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_rejects_damage() {
        let s = Settings {
            stages: vec![Stage { x: 400, y: 450 }, Stage { x: 800, y: 800 }],
            active: 1,
            rate: 1000,
            scroll_acceleration: true,
            motion_sync: false,
        };
        let text = to_text(&s);
        assert_eq!(from_text(&text), Some(s.clone()));
        assert_eq!(from_text(&text.replace("motion_sync=0", "motion_sync=2")), None);
        // A backup written before MotionSync was known still loads, with the default.
        let old = text.replace("motion_sync=0\n", "");
        assert_eq!(from_text(&old).map(|o| o.motion_sync), Some(true));
        assert_eq!(from_text(&text[..20]), None);
        assert_eq!(from_text(&text.replace("active=1", "active=7")), None);
        assert_eq!(from_text(&text.replace("1000", "12")), None);
    }
}

//! Reading and changing settings, independent of how the mouse is reached.

use crate::protocol::{
    decode_battery, decode_rate, decode_stages, decode_version, Read, Report, Settings, Stage, Write,
    MAX_STAGES,
};

pub trait Link {
    /// Sends a read command and returns the matching reply.
    fn query(&mut self, read: Read) -> Result<Report, String>;
    /// Sends a write command. The mouse does not reply to these.
    fn send(&mut self, write: &Write) -> Result<(), String>;
    /// Gives the mouse time to act on the last write.
    fn settle(&mut self) {}
}

pub fn read_version(link: &mut impl Link) -> Result<String, String> {
    Ok(decode_version(&link.query(Read::Version)?))
}

/// The battery level in percent. Only meaningful on firmware that
/// [`reports_battery`](crate::protocol::reports_battery).
pub fn read_battery(link: &mut impl Link) -> Result<u8, String> {
    decode_battery(&link.query(Read::Battery)?)
        .ok_or_else(|| "The mouse reported a battery level this app does not understand.".into())
}

pub fn read_settings(link: &mut impl Link) -> Result<Settings, String> {
    let (stages, active) = decode_stages(&link.query(Read::Stages)?)?;
    let settings = Settings {
        stages,
        active,
        rate: decode_rate(&link.query(Read::Rate)?),
        scroll_acceleration: link.query(Read::ScrollAcceleration)?[1] != 0,
        motion_sync: link.query(Read::MotionSync)?[1] != 0,
    };
    settings
        .check()
        .map_err(|e| format!("The mouse reported settings this app does not understand. {e}"))?;
    Ok(settings)
}

/// One change made in the window, applied to whatever the mouse holds at that moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    Use(usize),
    Dpi { index: usize, x: Option<u16>, y: Option<u16> },
    AddStage,
    RemoveStage(usize),
    JoinAxes,
    Rate(u16),
    ScrollAcceleration(bool),
    MotionSync(bool),
    Replace(Settings),
}

impl Edit {
    pub fn apply_to(&self, current: &Settings) -> Settings {
        let mut s = current.clone();
        match self {
            Edit::Use(index) if *index < s.stages.len() => s.active = *index as u8,
            Edit::Dpi { index, x, y } => {
                if let Some(stage) = s.stages.get_mut(*index) {
                    stage.x = x.unwrap_or(stage.x);
                    stage.y = y.unwrap_or(stage.y);
                }
            }
            Edit::AddStage if s.stages.len() < MAX_STAGES => {
                let last = s.stages.last().copied().unwrap_or(Stage { x: 800, y: 800 });
                s.stages.push(last);
            }
            Edit::RemoveStage(index) if *index < s.stages.len() && s.stages.len() > 1 => {
                s.stages.remove(*index);
                let active = s.active as usize;
                // Keep using the same stage, or its neighbour if that one was removed.
                let active = if *index < active { active - 1 } else { active };
                s.active = active.min(s.stages.len() - 1) as u8;
            }
            Edit::JoinAxes => s.stages.iter_mut().for_each(|stage| stage.y = stage.x),
            Edit::Rate(rate) => s.rate = *rate,
            Edit::ScrollAcceleration(on) => s.scroll_acceleration = *on,
            Edit::MotionSync(on) => s.motion_sync = *on,
            Edit::Replace(settings) => s = settings.clone(),
            Edit::Use(_) | Edit::AddStage | Edit::RemoveStage(_) => {}
        }
        s
    }
}

/// The writes that turn `current` into `wanted`, in a safe order.
pub fn changes(current: &Settings, wanted: &Settings) -> Vec<Write> {
    let mut writes = Vec::new();
    if current.scroll_acceleration != wanted.scroll_acceleration {
        writes.push(Write::ScrollAcceleration(wanted.scroll_acceleration));
    }
    if current.motion_sync != wanted.motion_sync {
        writes.push(Write::MotionSync(wanted.motion_sync));
    }
    if current.rate != wanted.rate {
        writes.push(Write::Rate(wanted.rate));
    }
    let select = |count: usize| Write::Active { index: wanted.active, count: count as u8 };
    if current.stages != wanted.stages {
        // The mouse must never point at a stage that no longer exists.
        if current.active as usize >= wanted.stages.len() {
            writes.push(select(current.stages.len()));
        }
        writes.push(Write::Stages(wanted.stages.clone()));
        // Selecting again makes the mouse use a new value for the active stage.
        writes.push(select(wanted.stages.len()));
    } else if current.active != wanted.active {
        writes.push(select(wanted.stages.len()));
    }
    writes
}

/// Changes only what differs, then reads everything back. `before_change` receives the
/// current settings before the first write; if it fails, nothing is written.
pub fn apply(
    link: &mut impl Link,
    wanted: &Settings,
    before_change: impl FnOnce(&Settings) -> Result<(), String>,
) -> Result<Settings, String> {
    wanted.check()?;
    let current = read_settings(link)?;
    let writes = changes(&current, wanted);
    if writes.is_empty() {
        return Ok(current);
    }
    before_change(&current)?;
    for write in &writes {
        link.send(write)?;
        link.settle();
    }
    let result = read_settings(link)?;
    if result == *wanted {
        Ok(result)
    } else {
        Err("The mouse did not keep the whole change.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::REPORT_LEN;

    /// Behaves like the firmware, including not checking what it is given.
    struct FakeMouse {
        settings: Settings,
        log: Vec<u8>,
        ignore_rate: bool,
    }

    impl Link for FakeMouse {
        fn query(&mut self, read: Read) -> Result<Report, String> {
            let mut r = [0; REPORT_LEN];
            r[0] = read.command();
            match read {
                Read::Version => r[1..4].copy_from_slice(&[1, 1, 0]),
                Read::Stages => {
                    r[1] = self.settings.stages.len() as u8;
                    r[2] = self.settings.active;
                    for (i, s) in self.settings.stages.iter().enumerate() {
                        r[3 + 4 * i..5 + 4 * i].copy_from_slice(&s.x.to_le_bytes());
                        r[5 + 4 * i..7 + 4 * i].copy_from_slice(&s.y.to_le_bytes());
                    }
                }
                Read::Rate => r[1..3].copy_from_slice(&self.settings.rate.to_le_bytes()),
                Read::ScrollAcceleration => r[1] = self.settings.scroll_acceleration as u8,
                Read::MotionSync => r[1] = self.settings.motion_sync as u8,
                Read::Battery => r[1] = 97,
            }
            Ok(r)
        }

        fn send(&mut self, write: &Write) -> Result<(), String> {
            self.log.push(write.encode()?[0]);
            match write {
                Write::Stages(s) => self.settings.stages = s.clone(),
                Write::Active { index, .. } => self.settings.active = *index,
                Write::Rate(r) if !self.ignore_rate => self.settings.rate = *r,
                Write::Rate(_) => {}
                Write::ScrollAcceleration(on) => self.settings.scroll_acceleration = *on,
                Write::MotionSync(on) => self.settings.motion_sync = *on,
            }
            assert!(
                (self.settings.active as usize) < self.settings.stages.len(),
                "active stage must always exist"
            );
            Ok(())
        }
    }

    fn settings(dpi: &[u16], active: u8) -> Settings {
        Settings {
            stages: dpi.iter().map(|&d| Stage { x: d, y: d }).collect(),
            active,
            rate: 1000,
            scroll_acceleration: false,
            motion_sync: true,
        }
    }

    fn fake(settings: Settings) -> FakeMouse {
        FakeMouse { settings, log: vec![], ignore_rate: false }
    }

    #[test]
    fn no_difference_sends_nothing_and_makes_no_backup() {
        let mut m = fake(settings(&[400, 800], 1));
        let same = m.settings.clone();
        apply(&mut m, &same, |_| panic!("no backup expected")).unwrap();
        assert!(m.log.is_empty());
    }

    #[test]
    fn sends_only_what_changed() {
        let mut m = fake(settings(&[400, 800], 1));
        let mut wanted = m.settings.clone();
        wanted.rate = 500;
        apply(&mut m, &wanted, |_| Ok(())).unwrap();
        assert_eq!(m.log, [0x26]);
        let mut wanted = m.settings.clone();
        wanted.motion_sync = false;
        assert_eq!(apply(&mut m, &wanted, |_| Ok(())).unwrap(), wanted);
        assert_eq!(m.log, [0x26, 0x27]);
    }

    #[test]
    fn shrinking_and_growing_never_leaves_a_missing_stage() {
        let mut m = fake(settings(&[400, 800, 1600, 3200], 3));
        let fewer = settings(&[400, 900], 0);
        assert_eq!(apply(&mut m, &fewer, |_| Ok(())).unwrap(), fewer);
        assert_eq!(m.log, [0x22, 0x21, 0x22]);
        let more = settings(&[400, 900, 1000, 1100, 1200], 4);
        assert_eq!(apply(&mut m, &more, |_| Ok(())).unwrap(), more);
    }

    #[test]
    fn removing_stages_keeps_the_stage_in_use() {
        let s = settings(&[400, 800, 1200], 1);
        assert_eq!(Edit::RemoveStage(0).apply_to(&s), settings(&[800, 1200], 0));
        assert_eq!(Edit::RemoveStage(2).apply_to(&s), settings(&[400, 800], 1));
        assert_eq!(Edit::RemoveStage(1).apply_to(&s), settings(&[400, 1200], 1));
        let last = settings(&[400, 800], 1);
        assert_eq!(Edit::RemoveStage(1).apply_to(&last), settings(&[400], 0));
        let only = settings(&[400], 0);
        assert_eq!(Edit::RemoveStage(0).apply_to(&only), only);
    }

    #[test]
    fn edits_ignore_stages_that_do_not_exist() {
        let s = settings(&[400; 8], 0);
        assert_eq!(Edit::AddStage.apply_to(&s), s);
        assert_eq!(Edit::Use(8).apply_to(&s), s);
        assert_eq!(Edit::Dpi { index: 9, x: Some(50), y: None }.apply_to(&s), s);
        let split = Edit::Dpi { index: 0, x: Some(600), y: None }.apply_to(&s);
        assert_eq!(split.stages[0], Stage { x: 600, y: 400 });
        assert_eq!(Edit::JoinAxes.apply_to(&split).stages[0], Stage { x: 600, y: 600 });
    }

    #[test]
    fn reads_the_battery_level() {
        let mut m = fake(settings(&[400], 0));
        assert_eq!(read_battery(&mut m), Ok(97));
        assert!(m.log.is_empty(), "reading must not write anything");
    }

    #[test]
    fn failed_backup_prevents_changes() {
        let mut m = fake(settings(&[400, 800], 1));
        let wanted = settings(&[400, 800], 0);
        assert!(apply(&mut m, &wanted, |_| Err("disk full".into())).is_err());
        assert!(m.log.is_empty());
    }

    #[test]
    fn reports_a_change_the_mouse_ignored() {
        let mut m = fake(settings(&[400, 800], 1));
        m.ignore_rate = true;
        let mut wanted = m.settings.clone();
        wanted.rate = 500;
        assert!(apply(&mut m, &wanted, |_| Ok(())).is_err());
    }
}

//! Message formats. Only the commands listed here can be sent: the firmware also has
//! commands that enter update mode, change the pairing or corrupt memory, and it does not
//! check values itself, so every value is checked before it is encoded.

pub const REPORT_LEN: usize = 64;
pub const MAX_STAGES: usize = 8;
pub const MIN_DPI: u16 = 50;
pub const MAX_DPI: u16 = 26_000;
/// All offered in the window. 1000-8000 Hz were measured over the 8K receiver with m68rate
/// (firmware 1.17). Over the cable the mouse reports at most 1000 Hz whatever is set.
pub const RATES: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];

pub type Report = [u8; REPORT_LEN];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stage {
    pub x: u16,
    pub y: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub stages: Vec<Stage>,
    /// Index into `stages`, starting at 0.
    pub active: u8,
    pub rate: u16,
    pub scroll_acceleration: bool,
    /// Sensor reads timed to the polling rate (PAW3395 bank 13 register 0x48 bit 0).
    /// On by default; the mouse's own button combination toggles the same setting.
    pub motion_sync: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    Version,
    Stages,
    Rate,
    ScrollAcceleration,
    MotionSync,
    /// Reliable from firmware 1.17; 1.10 reports 1-2% whatever the charge.
    Battery,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Write {
    Stages(Vec<Stage>),
    Active { index: u8, count: u8 },
    Rate(u16),
    ScrollAcceleration(bool),
    MotionSync(bool),
}

impl Read {
    pub fn command(self) -> u8 {
        match self {
            Read::Version => 0x02,
            Read::Stages => 0x04,
            Read::Rate => 0x06,
            Read::MotionSync => 0x07,
            Read::ScrollAcceleration => 0x08,
            Read::Battery => 0x0F,
        }
    }

    pub fn encode(self) -> Report {
        let mut report = [0; REPORT_LEN];
        report[0] = self.command();
        report
    }
}

impl Write {
    pub fn encode(&self) -> Result<Report, String> {
        let mut report = [0; REPORT_LEN];
        match self {
            Write::Stages(stages) => {
                check_stages(stages)?;
                report[0] = 0x21;
                report[1] = stages.len() as u8;
                for (stage, out) in stages.iter().zip(report[2..].chunks_exact_mut(4)) {
                    out[..2].copy_from_slice(&stage.x.to_le_bytes());
                    out[2..].copy_from_slice(&stage.y.to_le_bytes());
                }
            }
            Write::Active { index, count } => {
                if *count == 0 || *count as usize > MAX_STAGES || index >= count {
                    return Err("The active DPI stage does not exist.".into());
                }
                report[0] = 0x22;
                report[1] = *index;
            }
            Write::Rate(rate) => {
                check_rate(*rate)?;
                report[0] = 0x26;
                report[1..3].copy_from_slice(&rate.to_le_bytes());
            }
            Write::ScrollAcceleration(on) => {
                report[0] = 0x28;
                report[1] = *on as u8;
            }
            Write::MotionSync(on) => {
                report[0] = 0x27;
                report[1] = *on as u8;
            }
        }
        Ok(report)
    }
}

impl Settings {
    pub fn check(&self) -> Result<(), String> {
        check_stages(&self.stages)?;
        check_rate(self.rate)?;
        if self.active as usize >= self.stages.len() {
            return Err("The active DPI stage does not exist.".into());
        }
        Ok(())
    }
}

fn check_stages(stages: &[Stage]) -> Result<(), String> {
    if stages.is_empty() || stages.len() > MAX_STAGES {
        return Err(format!("There must be 1 to {MAX_STAGES} DPI stages."));
    }
    let valid = |v: u16| (MIN_DPI..=MAX_DPI).contains(&v);
    if !stages.iter().all(|s| valid(s.x) && valid(s.y)) {
        return Err(format!("DPI must be between {MIN_DPI} and {MAX_DPI}."));
    }
    Ok(())
}

fn check_rate(rate: u16) -> Result<(), String> {
    if RATES.contains(&rate) {
        Ok(())
    } else {
        Err(format!("{rate} Hz is not a supported polling rate."))
    }
}

pub fn decode_version(report: &Report) -> String {
    format!("{}.{}{}", report[1], report[2], report[3])
}

/// Returns the stages and the active index.
pub fn decode_stages(report: &Report) -> Result<(Vec<Stage>, u8), String> {
    let count = report[1] as usize;
    if count == 0 || count > MAX_STAGES || report[2] as usize >= count {
        return Err("The mouse sent DPI stages in an unexpected format.".into());
    }
    let stages = report[3..]
        .chunks_exact(4)
        .take(count)
        .map(|c| Stage {
            x: u16::from_le_bytes([c[0], c[1]]),
            y: u16::from_le_bytes([c[2], c[3]]),
        })
        .collect();
    Ok((stages, report[2]))
}

pub fn decode_rate(report: &Report) -> u16 {
    u16::from_le_bytes([report[1], report[2]])
}

/// The battery level in percent, or `None` for a value that cannot be a percentage.
pub fn decode_battery(report: &Report) -> Option<u8> {
    (report[1] <= 100).then_some(report[1])
}

/// Whether this firmware reports a usable battery level: 1.17 and later.
pub fn reports_battery(version: &str) -> bool {
    let mut parts = version.split('.').map(|p| p.parse::<u32>().ok());
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(major), Some(minor)) => (major, minor) >= (1, 17),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(bytes: &[u8]) -> Report {
        let mut r = [0; REPORT_LEN];
        r[..bytes.len()].copy_from_slice(bytes);
        r
    }

    // Recorded from a real mouse, firmware 1.10.
    const STAGES: [u8; 35] = [
        0x04, 0x08, 0x01, 0x90, 0x01, 0x90, 0x01, 0x20, 0x03, 0x20, 0x03, 0xB0, 0x04, 0xB0, 0x04,
        0x40, 0x06, 0x40, 0x06, 0x80, 0x0C, 0x80, 0x0C, 0xA0, 0x0F, 0xA0, 0x0F, 0x20, 0x1C, 0x20,
        0x1C, 0x90, 0x65, 0x90, 0x65,
    ];

    #[test]
    fn decodes_recorded_replies() {
        assert_eq!(decode_version(&report(&[2, 1, 1, 0])), "1.10");
        assert_eq!(decode_rate(&report(&[6, 0xE8, 0x03])), 1000);
        let (stages, active) = decode_stages(&report(&STAGES)).unwrap();
        let x: Vec<u16> = stages.iter().map(|s| s.x).collect();
        assert_eq!(x, [400, 800, 1200, 1600, 3200, 4000, 7200, 26000]);
        assert!(stages.iter().all(|s| s.x == s.y));
        assert_eq!(active, 1);
    }

    #[test]
    fn battery_needs_firmware_1_17() {
        // Recorded from a real mouse on firmware 1.17: 97%.
        assert_eq!(decode_battery(&report(&[0x0F, 0x61])), Some(97));
        assert_eq!(decode_battery(&report(&[0x0F, 101])), None);
        assert!(!reports_battery("1.10"));
        assert!(reports_battery("1.17"));
        assert!(reports_battery("1.20"));
        assert!(reports_battery("2.00"));
        assert!(!reports_battery(""));
    }

    #[test]
    fn encodes_stages_like_the_tested_script() {
        let r = Write::Stages(vec![Stage { x: 400, y: 800 }]).encode().unwrap();
        assert_eq!(r[..7], [0x21, 1, 0x90, 0x01, 0x20, 0x03, 0]);
        assert_eq!(Write::Rate(500).encode().unwrap()[..4], [0x26, 0xF4, 0x01, 0]);
        assert_eq!(Write::ScrollAcceleration(true).encode().unwrap()[..3], [0x28, 1, 0]);
        // Tested on firmware 1.17: 27 00 made 07 read 0, 27 01 made it read 1 again.
        assert_eq!(Write::MotionSync(false).encode().unwrap()[..3], [0x27, 0, 0]);
        assert_eq!(Read::MotionSync.encode()[..2], [0x07, 0]);
        assert_eq!(Write::Active { index: 4, count: 8 }.encode().unwrap()[..3], [0x22, 4, 0]);
    }

    #[test]
    fn rejects_unsafe_values() {
        let s = Stage { x: 800, y: 800 };
        assert!(Write::Stages(vec![]).encode().is_err());
        assert!(Write::Stages(vec![s; 9]).encode().is_err());
        assert!(Write::Stages(vec![Stage { x: 800, y: 26050 }]).encode().is_err());
        assert!(Write::Stages(vec![Stage { x: 0, y: 800 }]).encode().is_err());
        assert!(Write::Active { index: 3, count: 3 }.encode().is_err());
        assert!(Write::Active { index: 0, count: 0 }.encode().is_err());
        assert!(Write::Rate(0).encode().is_err());
        assert!(Write::Rate(1500).encode().is_err());
    }

    #[test]
    fn rejects_malformed_stage_replies() {
        assert!(decode_stages(&report(&[4, 1, 0, 0])).is_ok());
        // The receiver's generic "04 01" has one stage of 0 DPI, which fails the check.
        let (stages, active) = decode_stages(&report(&[4, 1])).unwrap();
        let s = Settings { stages, active, rate: 1000, scroll_acceleration: false, motion_sync: true };
        assert!(s.check().is_err());
        assert!(decode_stages(&report(&[4, 9])).is_err());
        assert!(decode_stages(&report(&[4, 2, 2])).is_err());
    }
}

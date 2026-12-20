//! Finds the mouse and exchanges reports with it.

use crate::mouse::Link;
use crate::protocol::{Read, Report, Write, REPORT_LEN};
use hidapi::{HidApi, HidDevice};
use std::{thread, time::Duration};

const VENDOR: u16 = 0x046A;
const MOUSE: u16 = 0x0335;
const RECEIVER: u16 = 0x0331;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Cable,
    ReceiverOnly,
    None,
}

pub struct Finder(HidApi);

impl Finder {
    pub fn new() -> Result<Self, String> {
        // Look only for the two devices below instead of opening every HID device.
        HidApi::disable_device_discovery();
        HidApi::new()
            .map(Finder)
            .map_err(|e| format!("Could not access USB devices: {e}"))
    }

    pub fn connection(&mut self) -> Connection {
        let _ = self.0.reset_devices();
        let _ = self.0.add_devices(VENDOR, MOUSE);
        if self.0.device_list().any(is_settings_interface) {
            return Connection::Cable;
        }
        let _ = self.0.add_devices(VENDOR, RECEIVER);
        if self.0.device_list().next().is_some() {
            Connection::ReceiverOnly
        } else {
            Connection::None
        }
    }

    pub fn open(&mut self) -> Result<HidLink, String> {
        self.connection();
        let info = self
            .0
            .device_list()
            .find(|d| is_settings_interface(d))
            .ok_or("Connect the mouse with its USB cable first.")?;
        info.open_device(&self.0)
            .map(HidLink)
            .map_err(|e| format!("Could not open the mouse. Close other mouse software, then try again. ({e})"))
    }
}

fn is_settings_interface(d: &hidapi::DeviceInfo) -> bool {
    d.product_id() == MOUSE && d.usage_page() == 0x0001 && d.usage() == 0x0000
}

pub struct HidLink(HidDevice);

impl HidLink {
    fn write(&self, report: &Report) -> Result<(), String> {
        let mut buffer = [0; REPORT_LEN + 1]; // the first byte is the report ID, always 0
        buffer[1..].copy_from_slice(report);
        self.0
            .write(&buffer)
            .map(|_| ())
            .map_err(|e| format!("Could not send to the mouse: {e}"))
    }
}

impl Link for HidLink {
    fn query(&mut self, read: Read) -> Result<Report, String> {
        let mut report = [0; REPORT_LEN];
        let failed = |e| format!("Could not read from the mouse: {e}");
        for _ in 0..8 {
            // discard replies left over from earlier requests
            if self.0.read_timeout(&mut report, 0).map_err(failed)? == 0 {
                break;
            }
        }
        self.write(&read.encode())?;
        for _ in 0..4 {
            match self.0.read_timeout(&mut report, 1000).map_err(failed)? {
                0 => break,
                n if n >= 4 && report[0] == read.command() => return Ok(report),
                _ => {}
            }
        }
        Err("The mouse did not answer.".into())
    }

    fn send(&mut self, write: &Write) -> Result<(), String> {
        self.write(&write.encode()?)
    }

    fn settle(&mut self) {
        thread::sleep(Duration::from_millis(250));
    }
}

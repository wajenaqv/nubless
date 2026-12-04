//! Talking to monitors over DDC/CI, the control channel inside the video cable.
//!
//! Windows does the wire work (dxva2.dll). This file declares the handful of
//! Windows functions it needs by hand, so the project has no crates to fetch.
//! Each setting on a monitor is a "VCP code": a number from 00 to FF with a
//! current value and a maximum.

use std::ptr::{null, null_mut};
use std::thread::sleep;
use std::time::Duration;

// Windows' own types, by the sizes they have.
type Handle = isize;
type Bool = i32;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MonitorInfoEx {
    size: u32,
    monitor: Rect,
    work: Rect,
    flags: u32,
    device: [u16; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PhysicalMonitor {
    handle: Handle,
    description: [u16; 128],
}

#[repr(C)]
struct DisplayDevice {
    size: u32,
    name: [u16; 32],
    string: [u16; 128],
    flags: u32,
    id: [u16; 128],
    key: [u16; 128],
}

type MonitorEnumProc = unsafe extern "system" fn(Handle, Handle, *mut Rect, isize) -> Bool;

// `unsafe extern` says: these functions live in a Windows DLL and Rust can't
// check them, so every call sits in an `unsafe { }` block.
#[link(name = "user32")]
unsafe extern "system" {
    fn EnumDisplayMonitors(hdc: Handle, clip: *const Rect, callback: MonitorEnumProc, data: isize) -> Bool;
    fn GetMonitorInfoW(monitor: Handle, info: *mut MonitorInfoEx) -> Bool;
    fn EnumDisplayDevicesW(device: *const u16, index: u32, out: *mut DisplayDevice, flags: u32) -> Bool;
}

#[link(name = "dxva2")]
unsafe extern "system" {
    fn GetNumberOfPhysicalMonitorsFromHMONITOR(monitor: Handle, count: *mut u32) -> Bool;
    fn GetPhysicalMonitorsFromHMONITOR(monitor: Handle, count: u32, out: *mut PhysicalMonitor) -> Bool;
    fn DestroyPhysicalMonitor(monitor: Handle) -> Bool;
    fn GetCapabilitiesStringLength(monitor: Handle, length: *mut u32) -> Bool;
    fn CapabilitiesRequestAndCapabilitiesReply(monitor: Handle, text: *mut u8, length: u32) -> Bool;
    fn GetVCPFeatureAndVCPFeatureReply(monitor: Handle, code: u8, kind: *mut u32, current: *mut u32, max: *mut u32) -> Bool;
    fn SetVCPFeature(monitor: Handle, code: u8, value: u32) -> Bool;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(key: isize, subkey: *const u16, options: u32, access: u32, out: *mut isize) -> i32;
    fn RegQueryValueExW(key: isize, name: *const u16, reserved: *mut u32, kind: *mut u32, data: *mut u8, size: *mut u32) -> i32;
    fn RegCloseKey(key: isize) -> i32;
}

/// One setting's answer from the monitor.
#[derive(Clone, Copy)]
pub struct Value {
    pub current: u32,
    pub max: u32,
}

pub struct Monitor {
    handle: Handle,
    /// 1, 2, ... in the order Windows lists the screens.
    pub number: usize,
    /// "Samsung Odyssey G60SD"
    pub name: String,
    /// The maker's id for the model, like "SAM75CB".
    pub id: String,
    /// Where the screen sits on the Windows desktop, in pixels. The main
    /// screen's top left is 0, 0; a screen to its left has a negative x.
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Drop for Monitor {
    fn drop(&mut self) {
        unsafe { DestroyPhysicalMonitor(self.handle) };
    }
}

impl Monitor {
    /// Read a setting. DDC/CI drops a message now and then, so try a few times.
    pub fn get(&self, code: u8, tries: u32) -> Option<Value> {
        for attempt in 0..tries {
            if attempt > 0 {
                sleep(Duration::from_millis(50));
            }
            let (mut kind, mut current, mut max) = (0u32, 0u32, 0u32);
            let ok = unsafe { GetVCPFeatureAndVCPFeatureReply(self.handle, code, &mut kind, &mut current, &mut max) };
            if ok != 0 {
                return Some(Value { current, max });
            }
        }
        None
    }

    /// Write a setting. True means the monitor took the message, not that it obeyed.
    /// Tried a few times, like reading: the LG dropped one write in testing.
    pub fn set(&self, code: u8, value: u32) -> bool {
        for attempt in 0..3 {
            if attempt > 0 {
                sleep(Duration::from_millis(80));
            }
            if unsafe { SetVCPFeature(self.handle, code, value) } != 0 {
                return true;
            }
        }
        false
    }

    /// The monitor's own list of what it supports, as it sends it. Takes a second or two.
    pub fn capabilities(&self) -> Option<String> {
        let mut length = 0u32;
        if unsafe { GetCapabilitiesStringLength(self.handle, &mut length) } == 0 || length == 0 {
            return None;
        }
        let mut buffer = vec![0u8; length as usize];
        if unsafe { CapabilitiesRequestAndCapabilitiesReply(self.handle, buffer.as_mut_ptr(), length) } == 0 {
            return None;
        }
        let end = buffer.iter().position(|b| *b == 0).unwrap_or(buffer.len());
        Some(String::from_utf8_lossy(&buffer[..end]).into_owned())
    }
}

/// Every monitor Windows can reach over DDC/CI.
pub fn all() -> Vec<Monitor> {
    let mut screens: Vec<Handle> = Vec::new();
    unsafe { EnumDisplayMonitors(0, null(), collect, &mut screens as *mut Vec<Handle> as isize) };

    let mut found = Vec::new();
    for screen in screens {
        let mut info = MonitorInfoEx {
            size: size_of::<MonitorInfoEx>() as u32,
            monitor: Rect::default(),
            work: Rect::default(),
            flags: 0,
            device: [0; 32],
        };
        if unsafe { GetMonitorInfoW(screen, &mut info) } == 0 {
            continue;
        }
        // One Windows screen is usually one monitor; more when screens are mirrored.
        let mut count = 0u32;
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(screen, &mut count) } == 0 || count == 0 {
            continue;
        }
        let mut physical = vec![PhysicalMonitor { handle: 0, description: [0; 128] }; count as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(screen, count, physical.as_mut_ptr()) } == 0 {
            continue;
        }
        for (index, p) in physical.iter().enumerate() {
            let (id, name) = identify(&info.device, index as u32, &p.description);
            found.push(Monitor {
                handle: p.handle,
                number: found.len() + 1,
                name,
                id,
                x: info.monitor.left,
                y: info.monitor.top,
                width: info.monitor.right - info.monitor.left,
                height: info.monitor.bottom - info.monitor.top,
            });
        }
    }
    found
}

/// Windows calls this once per screen; `data` is the list we handed it.
unsafe extern "system" fn collect(screen: Handle, _hdc: Handle, _rect: *mut Rect, data: isize) -> Bool {
    let screens = unsafe { &mut *(data as *mut Vec<Handle>) };
    screens.push(screen);
    1
}

/// The model id and a readable name for the monitor on a display output.
fn identify(adapter: &[u16; 32], index: u32, fallback: &[u16; 128]) -> (String, String) {
    let mut device = DisplayDevice {
        size: size_of::<DisplayDevice>() as u32,
        name: [0; 32],
        string: [0; 128],
        flags: 0,
        id: [0; 128],
        key: [0; 128],
    };
    // With this flag the id comes back as a device path:
    // \\?\DISPLAY#SAM75CB#5&15243814&0&UID4353#{...}
    const INTERFACE_NAME: u32 = 1;
    if unsafe { EnumDisplayDevicesW(adapter.as_ptr(), index, &mut device, INTERFACE_NAME) } == 0 {
        return (String::new(), text(fallback));
    }
    let path = text(&device.id);
    let parts: Vec<&str> = path.split('#').collect();
    if parts.len() < 3 {
        return (String::new(), text(fallback));
    }
    let id = parts[1].to_string();
    let model = edid_name(&id, parts[2]).unwrap_or_default();
    let maker = maker(&id);
    let name = if model.is_empty() {
        format!("{maker} {id}").trim().to_string()
    } else if maker.is_empty() || model.to_lowercase().starts_with(&maker.to_lowercase()) {
        model
    } else {
        format!("{maker} {model}")
    };
    (id, name)
}

/// The model name the monitor reports about itself (its EDID), which Windows
/// keeps in the registry.
fn edid_name(id: &str, instance: &str) -> Option<String> {
    let path = wide(&format!(
        "SYSTEM\\CurrentControlSet\\Enum\\DISPLAY\\{id}\\{instance}\\Device Parameters"
    ));
    let value = wide("EDID");
    const LOCAL_MACHINE: isize = 0x8000_0002u32 as i32 as isize;
    const READ: u32 = 0x20019;

    let mut key = 0isize;
    if unsafe { RegOpenKeyExW(LOCAL_MACHINE, path.as_ptr(), 0, READ, &mut key) } != 0 {
        return None;
    }
    let mut edid = [0u8; 4096];
    let mut size = edid.len() as u32;
    let status = unsafe { RegQueryValueExW(key, value.as_ptr(), null_mut(), null_mut(), edid.as_mut_ptr(), &mut size) };
    unsafe { RegCloseKey(key) };
    if status != 0 || size < 128 {
        return None;
    }
    // Four 18-byte descriptors; the one tagged FC holds the name, ended by a line feed.
    for start in [54, 72, 90, 108] {
        let d = &edid[start..start + 18];
        if d[0] == 0 && d[1] == 0 && d[2] == 0 && d[3] == 0xFC {
            let name: String = d[5..].iter().take_while(|b| **b != 0x0A).map(|b| *b as char).collect();
            return Some(name.trim().to_string());
        }
    }
    None
}

/// The first three letters of a model id are the maker's registered code.
fn maker(id: &str) -> &'static str {
    match id.get(..3).unwrap_or("") {
        "SAM" => "Samsung",
        "GSM" => "LG",
        "DEL" => "Dell",
        "ACI" | "AUS" => "Asus",
        "ACR" => "Acer",
        "BNQ" => "BenQ",
        "HWP" | "HPN" => "HP",
        "LEN" => "Lenovo",
        "MSI" => "MSI",
        "AOC" => "AOC",
        "GBT" => "Gigabyte",
        "PHL" => "Philips",
        "VSC" => "ViewSonic",
        _ => "",
    }
}

/// A Rust string as Windows wants it: UTF-16 with a zero at the end.
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The other way: a zero-ended UTF-16 buffer as a Rust string.
fn text(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

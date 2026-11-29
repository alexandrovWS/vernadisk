//! Salud de los discos (al estilo CrystalDiskInfo): temperatura, vida útil,
//! horas encendido, datos escritos y errores.
//!
//! Fuentes, en orden:
//! 1. `smartctl` (smartmontools) si está instalado: el más completo, en los 3 sistemas.
//! 2. Nativo:
//!    - macOS: registro SMART de NVMe leído por IOKit (sin permisos especiales).
//!    - Windows: contadores de confiabilidad de Storage (PowerShell).
//!    - Linux: sysfs (modelo y temperatura de NVMe).

use crate::platform::Os;
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Good,
    Caution,
    Bad,
    Unknown,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct DiskHealth {
    /// Identificador del sistema (disk0, nvme0n1, 0…).
    pub id: String,
    pub model: String,
    pub serial: Option<String>,
    pub firmware: Option<String>,
    /// NVMe, SATA, USB…
    pub interface: Option<String>,
    pub ssd: Option<bool>,
    pub capacity: Option<u64>,
    pub status: Status,
    /// Por qué el estado no es "bueno".
    pub reasons: Vec<String>,
    pub temperature_c: Option<f64>,
    /// Vida restante estimada (100 = nuevo).
    pub life_left_pct: Option<f64>,
    pub available_spare_pct: Option<f64>,
    pub power_on_hours: Option<u64>,
    pub power_cycles: Option<u64>,
    pub unsafe_shutdowns: Option<u64>,
    pub data_read_bytes: Option<u64>,
    pub data_written_bytes: Option<u64>,
    pub media_errors: Option<u64>,
    pub reallocated_sectors: Option<u64>,
    pub trim: Option<bool>,
    /// "smartctl", "macos-nvme", "windows", "linux-sysfs", "basic".
    pub source: String,
}

impl DiskHealth {
    fn new(id: String, model: String, source: &str) -> Self {
        DiskHealth {
            id,
            model,
            serial: None,
            firmware: None,
            interface: None,
            ssd: None,
            capacity: None,
            status: Status::Unknown,
            reasons: vec![],
            temperature_c: None,
            life_left_pct: None,
            available_spare_pct: None,
            power_on_hours: None,
            power_cycles: None,
            unsafe_shutdowns: None,
            data_read_bytes: None,
            data_written_bytes: None,
            media_errors: None,
            reallocated_sectors: None,
            trim: None,
            source: source.into(),
        }
    }

    /// Calcula el estado con umbrales parecidos a CrystalDiskInfo.
    fn evaluate(&mut self, smart_ok: Option<bool>) {
        let mut st = Status::Good;
        let mut bump = |s: Status, why: String, reasons: &mut Vec<String>| {
            if (s == Status::Bad) || (s == Status::Caution && st == Status::Good) {
                st = s;
            }
            reasons.push(why);
        };
        let mut reasons = Vec::new();
        if smart_ok == Some(false) {
            bump(Status::Bad, "El disco reporta una falla SMART. Respalda tus datos cuanto antes.".into(), &mut reasons);
        }
        if let Some(l) = self.life_left_pct {
            if l <= 10.0 {
                bump(Status::Bad, format!("Le queda {l:.0}% de vida útil."), &mut reasons);
            } else if l <= 30.0 {
                bump(Status::Caution, format!("Le queda {l:.0}% de vida útil."), &mut reasons);
            }
        }
        if let Some(s) = self.available_spare_pct {
            if s < 10.0 {
                bump(Status::Bad, format!("Reserva de bloques al {s:.0}%."), &mut reasons);
            }
        }
        if let Some(e) = self.media_errors.filter(|e| *e > 0) {
            bump(Status::Caution, format!("{e} errores de lectura/escritura registrados."), &mut reasons);
        }
        if let Some(r) = self.reallocated_sectors.filter(|r| *r > 0) {
            bump(Status::Caution, format!("{r} sectores reasignados."), &mut reasons);
        }
        if let Some(t) = self.temperature_c {
            if t >= 70.0 {
                bump(Status::Caution, format!("Temperatura alta ({t:.0} °C)."), &mut reasons);
            }
        }
        let known = smart_ok.is_some() || self.life_left_pct.is_some() || self.media_errors.is_some();
        self.status = if known { st } else { Status::Unknown };
        self.reasons = reasons;
    }
}

pub fn all() -> Vec<DiskHealth> {
    if let Some(v) = smartctl::read().filter(|v| !v.is_empty()) {
        return v;
    }
    match Os::current() {
        Os::Macos => macos::read(),
        Os::Windows => windows::read(),
        Os::Linux => linux::read(),
    }
}

fn run(cmd: &str, args: &[&str]) -> Option<Vec<u8>> {
    let out = Command::new(cmd).args(args).output().ok()?;
    // smartctl usa bits del código de salida para avisos: no es un error.
    if out.stdout.is_empty() {
        return None;
    }
    Some(out.stdout)
}

// ── smartctl ────────────────────────────────────────────
mod smartctl {
    use super::*;
    use serde_json::Value;

    fn bin() -> Option<String> {
        let candidates = [
            "smartctl",
            "/opt/homebrew/sbin/smartctl",
            "/usr/local/sbin/smartctl",
            "/usr/sbin/smartctl",
            r"C:\Program Files\smartmontools\bin\smartctl.exe",
        ];
        candidates.iter().find(|c| Command::new(c).arg("--version").output().is_ok_and(|o| o.status.success())).map(|s| s.to_string())
    }

    pub fn read() -> Option<Vec<DiskHealth>> {
        let bin = bin()?;
        let scan: Value = serde_json::from_slice(&run(&bin, &["--scan", "-j"])?).ok()?;
        let mut out = Vec::new();
        for d in scan["devices"].as_array()? {
            let name = d["name"].as_str().unwrap_or_default();
            let Some(raw) = run(&bin, &["-a", "-j", name]) else { continue };
            let Ok(v) = serde_json::from_slice::<Value>(&raw) else { continue };
            let model = v["model_name"].as_str().unwrap_or(name).to_string();
            let mut h = DiskHealth::new(name.to_string(), model, "smartctl");
            h.serial = v["serial_number"].as_str().map(String::from);
            h.firmware = v["firmware_version"].as_str().map(String::from);
            h.interface = v["device"]["protocol"].as_str().map(String::from);
            h.capacity = v["user_capacity"]["bytes"].as_u64();
            h.ssd = v["rotation_rate"].as_u64().map(|r| r == 0).or(Some(h.interface.as_deref() == Some("NVMe")));
            h.temperature_c = v["temperature"]["current"].as_f64();
            h.power_on_hours = v["power_on_time"]["hours"].as_u64();
            h.power_cycles = v["power_cycle_count"].as_u64();
            h.trim = v["trim"]["supported"].as_bool();
            let nv = &v["nvme_smart_health_information_log"];
            if nv.is_object() {
                h.life_left_pct = nv["percentage_used"].as_f64().map(|u| (100.0 - u).max(0.0));
                h.available_spare_pct = nv["available_spare"].as_f64();
                h.media_errors = nv["media_errors"].as_u64();
                h.unsafe_shutdowns = nv["unsafe_shutdowns"].as_u64();
                h.data_read_bytes = nv["data_units_read"].as_u64().map(|u| u * 512_000);
                h.data_written_bytes = nv["data_units_written"].as_u64().map(|u| u * 512_000);
            }
            for a in v["ata_smart_attributes"]["table"].as_array().into_iter().flatten() {
                let raw = a["raw"]["value"].as_u64();
                match a["id"].as_u64() {
                    Some(5) => h.reallocated_sectors = raw,
                    Some(231) | Some(169) | Some(177) | Some(202) => {
                        h.life_left_pct = h.life_left_pct.or(a["value"].as_f64().map(|x| x.min(100.0)))
                    }
                    Some(241) => h.data_written_bytes = h.data_written_bytes.or(raw.map(|r| r * 512)),
                    Some(242) => h.data_read_bytes = h.data_read_bytes.or(raw.map(|r| r * 512)),
                    _ => {}
                }
            }
            h.evaluate(v["smart_status"]["passed"].as_bool());
            out.push(h);
        }
        Some(out)
    }
}

// ── macOS ───────────────────────────────────────────────
mod macos {
    use super::*;
    use serde_json::Value;

    pub fn read() -> Vec<DiskHealth> {
        let mut out = Vec::new();
        let nvme = system_profiler("SPNVMeDataType");
        let sata = system_profiler("SPSerialATADataType");
        let smart_logs = nvme_smart::read_all();
        for (kind, items) in [("NVMe", nvme), ("SATA", sata)] {
            for it in items {
                let id = it["bsd_name"].as_str().unwrap_or_default().to_string();
                let model = it["device_model"].as_str().or(it["_name"].as_str()).unwrap_or("Disco").trim().to_string();
                let mut h = DiskHealth::new(id.clone(), model.clone(), "basic");
                h.serial = it["device_serial"].as_str().map(String::from);
                h.firmware = it["device_revision"].as_str().map(|s| s.trim().to_string());
                h.interface = Some(kind.into());
                h.ssd = Some(kind == "NVMe" || it["spsata_medium_type"].as_str() == Some("Solid State"));
                h.capacity = it["size_in_bytes"].as_u64();
                h.trim = it["spnvme_trim_support"].as_str().or(it["spsata_trim_support"].as_str()).map(|s| s == "Yes");
                let smart_ok = it["smart_status"].as_str().map(|s| s == "Verified");
                if kind == "NVMe" {
                    if let Some(log) = smart_logs.iter().find(|l| l.serial.as_deref() == h.serial.as_deref() || smart_logs.len() == 1) {
                        log.apply(&mut h);
                        h.source = "macos-nvme".into();
                    }
                }
                h.evaluate(smart_ok);
                out.push(h);
            }
        }
        out
    }

    fn system_profiler(t: &str) -> Vec<Value> {
        let Some(raw) = run("system_profiler", &[t, "-json"]) else { return vec![] };
        let v: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
        v[t].as_array()
            .into_iter()
            .flatten()
            .flat_map(|ctrl| ctrl["_items"].as_array().cloned().unwrap_or_default())
            .collect()
    }

    /// Lectura del registro SMART de NVMe por IOKit (como smartmontools en macOS).
    pub mod nvme_smart {
        use super::super::DiskHealth;

        pub struct Log {
            pub serial: Option<String>,
            pub raw: [u8; 512],
        }

        fn u128le(b: &[u8]) -> u128 {
            let mut a = [0u8; 16];
            a.copy_from_slice(&b[..16]);
            u128::from_le_bytes(a)
        }

        impl Log {
            pub fn apply(&self, h: &mut DiskHealth) {
                let r = &self.raw;
                let kelvin = u16::from_le_bytes([r[1], r[2]]);
                if kelvin > 0 {
                    h.temperature_c = Some(kelvin as f64 - 273.15);
                }
                h.available_spare_pct = Some(r[3] as f64);
                h.life_left_pct = Some((100.0 - r[5] as f64).max(0.0));
                h.data_read_bytes = Some((u128le(&r[32..]) * 512_000).min(u64::MAX as u128) as u64);
                h.data_written_bytes = Some((u128le(&r[48..]) * 512_000).min(u64::MAX as u128) as u64);
                h.power_cycles = Some(u128le(&r[112..]) as u64);
                h.power_on_hours = Some(u128le(&r[128..]) as u64);
                h.unsafe_shutdowns = Some(u128le(&r[144..]) as u64);
                h.media_errors = Some(u128le(&r[160..]) as u64);
            }
        }

        #[cfg(target_os = "macos")]
        pub fn read_all() -> Vec<Log> {
            unsafe { ffi::read_all() }
        }
        #[cfg(not(target_os = "macos"))]
        pub fn read_all() -> Vec<Log> {
            vec![]
        }

        #[cfg(target_os = "macos")]
        mod ffi {
            #![allow(non_upper_case_globals, non_snake_case)]
            use super::Log;
            use std::ffi::{c_char, c_void, CStr, CString};

            type CFTypeRef = *const c_void;
            type CFStringRef = *const c_void;
            type CFUUIDRef = *const c_void;
            type IoObject = u32;
            type KernReturn = i32;

            #[repr(C)]
            #[derive(Clone, Copy)]
            struct CFUUIDBytes([u8; 16]);

            #[repr(C)]
            struct IUnknownVTbl {
                _reserved: *mut c_void,
                query_interface: unsafe extern "C" fn(*mut c_void, CFUUIDBytes, *mut *mut c_void) -> i32,
                add_ref: unsafe extern "C" fn(*mut c_void) -> u32,
                release: unsafe extern "C" fn(*mut c_void) -> u32,
            }

            #[repr(C)]
            struct SmartVTbl {
                base: IUnknownVTbl,
                version: u16,
                revision: u16,
                smart_read_data: unsafe extern "C" fn(*mut c_void, *mut u8) -> KernReturn,
            }

            #[link(name = "IOKit", kind = "framework")]
            extern "C" {
                fn IOServiceMatching(name: *const c_char) -> *mut c_void;
                fn IOServiceGetMatchingServices(port: u32, matching: *mut c_void, it: *mut IoObject) -> KernReturn;
                fn IOIteratorNext(it: IoObject) -> IoObject;
                fn IOObjectRelease(o: IoObject) -> KernReturn;
                fn IORegistryEntryCreateCFProperty(e: IoObject, key: CFStringRef, alloc: *const c_void, opts: u32) -> CFTypeRef;
                fn IOCreatePlugInInterfaceForService(
                    s: IoObject,
                    plugin_type: CFUUIDRef,
                    iface_type: CFUUIDRef,
                    out: *mut *mut *mut IUnknownVTbl,
                    score: *mut i32,
                ) -> KernReturn;
            }

            #[link(name = "CoreFoundation", kind = "framework")]
            extern "C" {
                fn CFStringCreateWithCString(a: *const c_void, s: *const c_char, enc: u32) -> CFStringRef;
                fn CFUUIDGetConstantUUIDWithBytes(a: *const c_void, b0: u8, b1: u8, b2: u8, b3: u8, b4: u8, b5: u8, b6: u8, b7: u8, b8: u8, b9: u8, b10: u8, b11: u8, b12: u8, b13: u8, b14: u8, b15: u8) -> CFUUIDRef;
                fn CFUUIDGetUUIDBytes(u: CFUUIDRef) -> CFUUIDBytes;
                fn CFRelease(t: CFTypeRef);
                fn CFGetTypeID(t: CFTypeRef) -> usize;
                fn CFBooleanGetTypeID() -> usize;
                fn CFBooleanGetValue(b: CFTypeRef) -> u8;
                fn CFDictionaryGetTypeID() -> usize;
                fn CFDictionaryGetValue(d: CFTypeRef, k: *const c_void) -> CFTypeRef;
                fn CFStringGetTypeID() -> usize;
                fn CFStringGetCString(s: CFStringRef, buf: *mut c_char, len: isize, enc: u32) -> u8;
            }

            const UTF8: u32 = 0x0800_0100;

            unsafe fn uuid(b: [u8; 16]) -> CFUUIDRef {
                CFUUIDGetConstantUUIDWithBytes(
                    std::ptr::null(), b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15],
                )
            }

            unsafe fn cfstr(s: &str) -> CFStringRef {
                let c = CString::new(s).unwrap();
                CFStringCreateWithCString(std::ptr::null(), c.as_ptr(), UTF8)
            }

            unsafe fn bool_prop(e: IoObject, key: &str) -> bool {
                let k = cfstr(key);
                let v = IORegistryEntryCreateCFProperty(e, k, std::ptr::null(), 0);
                CFRelease(k);
                if v.is_null() {
                    return false;
                }
                let r = CFGetTypeID(v) == CFBooleanGetTypeID() && CFBooleanGetValue(v) != 0;
                CFRelease(v);
                r
            }

            unsafe fn serial(e: IoObject) -> Option<String> {
                let k = cfstr("Device Characteristics");
                let d = IORegistryEntryCreateCFProperty(e, k, std::ptr::null(), 0);
                CFRelease(k);
                if d.is_null() {
                    return None;
                }
                let mut out = None;
                if CFGetTypeID(d) == CFDictionaryGetTypeID() {
                    let sk = cfstr("Serial Number");
                    let s = CFDictionaryGetValue(d, sk);
                    if !s.is_null() && CFGetTypeID(s) == CFStringGetTypeID() {
                        let mut buf = [0 as c_char; 128];
                        if CFStringGetCString(s, buf.as_mut_ptr(), 128, UTF8) != 0 {
                            out = Some(CStr::from_ptr(buf.as_ptr()).to_string_lossy().trim().to_string());
                        }
                    }
                    CFRelease(sk);
                }
                CFRelease(d);
                out
            }

            pub unsafe fn read_all() -> Vec<Log> {
                // UUIDs de IONVMeFamily (los mismos que usa smartmontools).
                let user_client = uuid([0xAA, 0x0F, 0xA6, 0xF9, 0xC2, 0xD6, 0x45, 0x7F, 0xB1, 0x0B, 0x59, 0xA1, 0x32, 0x53, 0x29, 0x2F]);
                let smart_iface = uuid([0xCC, 0xD1, 0xDB, 0x19, 0xFD, 0x9A, 0x4D, 0xAF, 0xBF, 0x95, 0x12, 0x45, 0x4B, 0x23, 0x0A, 0xB6]);
                let cf_plugin = uuid([0xC2, 0x44, 0xE8, 0x58, 0x10, 0x9C, 0x11, 0xD4, 0x91, 0xD4, 0x00, 0x50, 0xE4, 0xC6, 0x42, 0x6F]);
                let mut out = Vec::new();
                let name = CString::new("IOBlockStorageDevice").unwrap();
                let mut it: IoObject = 0;
                if IOServiceGetMatchingServices(0, IOServiceMatching(name.as_ptr()), &mut it) != 0 {
                    return out;
                }
                loop {
                    let dev = IOIteratorNext(it);
                    if dev == 0 {
                        break;
                    }
                    if bool_prop(dev, "NVMe SMART Capable") {
                        let mut plugin: *mut *mut IUnknownVTbl = std::ptr::null_mut();
                        let mut score = 0;
                        if IOCreatePlugInInterfaceForService(dev, user_client, cf_plugin, &mut plugin, &mut score) == 0 && !plugin.is_null() {
                            let mut smart: *mut c_void = std::ptr::null_mut();
                            let qi = ((**plugin).query_interface)(plugin as *mut c_void, CFUUIDGetUUIDBytes(smart_iface), &mut smart);
                            if qi == 0 && !smart.is_null() {
                                let vt = *(smart as *mut *mut SmartVTbl);
                                let mut raw = [0u8; 512];
                                if ((*vt).smart_read_data)(smart, raw.as_mut_ptr()) == 0 {
                                    out.push(Log { serial: serial(dev), raw });
                                }
                                ((*vt).base.release)(smart);
                            }
                            ((**plugin).release)(plugin as *mut c_void);
                        }
                    }
                    IOObjectRelease(dev);
                }
                IOObjectRelease(it);
                out
            }
        }
    }
}

// ── Windows ─────────────────────────────────────────────
mod windows {
    use super::*;
    use serde_json::Value;

    pub fn read() -> Vec<DiskHealth> {
        let script = "Get-PhysicalDisk | ForEach-Object { $r = $_ | Get-StorageReliabilityCounter -EA SilentlyContinue; \
            [pscustomobject]@{ Id=$_.DeviceId; Model=$_.FriendlyName; Serial=$_.SerialNumber; Fw=$_.FirmwareVersion; Bus=[string]$_.BusType; \
            Media=[string]$_.MediaType; Size=$_.Size; Health=[string]$_.HealthStatus; Temp=$r.Temperature; Wear=$r.Wear; Hours=$r.PowerOnHours; \
            Cycles=$r.StartStopCycleCount; ReadErr=$r.ReadErrorsTotal; WriteErr=$r.WriteErrorsTotal } } | ConvertTo-Json -Compress";
        let Some(raw) = run("powershell", &["-NoProfile", "-NonInteractive", "-Command", script]) else { return vec![] };
        let v: Value = serde_json::from_slice(&raw).unwrap_or(Value::Null);
        let list = if v.is_array() { v.as_array().cloned().unwrap_or_default() } else { vec![v] };
        list.into_iter()
            .filter(|d| d.is_object())
            .map(|d| {
                let mut h = DiskHealth::new(
                    d["Id"].as_str().map(String::from).unwrap_or_else(|| d["Id"].to_string()),
                    d["Model"].as_str().unwrap_or("Disco").trim().into(),
                    "windows",
                );
                h.serial = d["Serial"].as_str().map(|s| s.trim().to_string());
                h.firmware = d["Fw"].as_str().map(String::from);
                h.interface = d["Bus"].as_str().map(String::from);
                h.ssd = d["Media"].as_str().map(|m| m == "SSD");
                h.capacity = d["Size"].as_u64();
                h.temperature_c = d["Temp"].as_f64().filter(|t| *t > 0.0);
                h.life_left_pct = d["Wear"].as_f64().map(|w| (100.0 - w).max(0.0));
                h.power_on_hours = d["Hours"].as_u64();
                h.power_cycles = d["Cycles"].as_u64();
                let errs = d["ReadErr"].as_u64().unwrap_or(0) + d["WriteErr"].as_u64().unwrap_or(0);
                if d["ReadErr"].is_number() || d["WriteErr"].is_number() {
                    h.media_errors = Some(errs);
                }
                let smart_ok = d["Health"].as_str().map(|s| s == "Healthy");
                h.evaluate(smart_ok);
                h
            })
            .collect()
    }
}

// ── Linux ───────────────────────────────────────────────
mod linux {
    use super::*;

    pub fn read() -> Vec<DiskHealth> {
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir("/sys/block") else { return out };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with("loop") || name.starts_with("ram") || name.starts_with("zram") || name.starts_with("dm-") {
                continue;
            }
            let base = e.path();
            let read = |p: &str| std::fs::read_to_string(base.join(p)).ok().map(|s| s.trim().to_string());
            let model = read("device/model").unwrap_or_else(|| name.clone());
            let mut h = DiskHealth::new(name.clone(), model, "linux-sysfs");
            h.serial = read("device/serial");
            h.firmware = read("device/firmware_rev");
            h.ssd = read("queue/rotational").map(|r| r == "0");
            h.capacity = read("size").and_then(|s| s.parse::<u64>().ok()).map(|s| s * 512);
            h.interface = Some(if name.starts_with("nvme") { "NVMe" } else { "SATA/USB" }.into());
            if let Ok(hw) = std::fs::read_dir(base.join("device/hwmon").as_path()).or_else(|_| std::fs::read_dir(base.join("device/device/hwmon"))) {
                for m in hw.flatten() {
                    if let Ok(t) = std::fs::read_to_string(m.path().join("temp1_input")) {
                        h.temperature_c = t.trim().parse::<f64>().ok().map(|x| x / 1000.0);
                    }
                }
            }
            h.evaluate(None);
            out.push(h);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_wear_and_failures() {
        let mut h = DiskHealth::new("d".into(), "m".into(), "t");
        h.life_left_pct = Some(95.0);
        h.evaluate(Some(true));
        assert_eq!(h.status, Status::Good);
        h.life_left_pct = Some(20.0);
        h.evaluate(Some(true));
        assert_eq!(h.status, Status::Caution);
        h.evaluate(Some(false));
        assert_eq!(h.status, Status::Bad);
        let mut u = DiskHealth::new("d".into(), "m".into(), "t");
        u.evaluate(None);
        assert_eq!(u.status, Status::Unknown);
    }

    #[test]
    fn parses_nvme_log() {
        let mut raw = [0u8; 512];
        raw[1..3].copy_from_slice(&(310u16).to_le_bytes()); // 36.85 °C
        raw[3] = 100;
        raw[5] = 4; // 4 % usado
        raw[128] = 200; // 200 horas
        let log = macos::nvme_smart::Log { serial: None, raw };
        let mut h = DiskHealth::new("d".into(), "m".into(), "t");
        log.apply(&mut h);
        assert_eq!(h.life_left_pct, Some(96.0));
        assert_eq!(h.power_on_hours, Some(200));
        assert!((h.temperature_c.unwrap() - 36.85).abs() < 0.01);
    }
}

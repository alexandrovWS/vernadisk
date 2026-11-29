//! Estado de discos, volúmenes y particiones.
//!
//! Solo lectura. Crear o cambiar particiones se hace, por ahora, con la
//! herramienta del sistema (`platform::open_partition_tool`).

use crate::platform::Os;
use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Volume {
    pub name: String,
    pub mount: String,
    pub fs: String,
    pub total: u64,
    pub available: u64,
    pub removable: bool,
    /// "ssd", "hdd" o "unknown".
    pub kind: String,
    /// El volumen donde vive el sistema.
    pub is_system: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Partition {
    pub id: String,
    pub size: u64,
    pub kind: String,
    pub fs: Option<String>,
    pub label: Option<String>,
    pub mount: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PhysicalDisk {
    pub id: String,
    pub name: String,
    pub size: u64,
    pub internal: Option<bool>,
    pub ssd: Option<bool>,
    /// Estado SMART o de salud según el sistema ("Verified", "Healthy"…).
    pub health: Option<String>,
    pub partitions: Vec<Partition>,
}

pub fn volumes() -> Vec<Volume> {
    let Ok(disks) = sysinfo::Disks::new_with_refreshed_list() else { return vec![] };
    let mut out: Vec<Volume> = disks
        .iter()
        .map(|d| {
            let mount = d.mount_point().to_string_lossy().into_owned();
            Volume {
                name: d.name().to_string_lossy().into_owned(),
                is_system: mount == "/" || mount.eq_ignore_ascii_case("C:\\"),
                mount,
                fs: d.file_system().to_string_lossy().into_owned(),
                total: d.total_space(),
                available: d.available_space(),
                removable: d.is_removable(),
                kind: match d.kind() {
                    sysinfo::DiskKind::SSD => "ssd",
                    sysinfo::DiskKind::HDD => "hdd",
                    _ => "unknown",
                }
                .into(),
            }
        })
        .filter(|v| v.total > 0)
        .filter(|v| !is_hidden_mount(&v.mount))
        .collect();
    // En macOS, / y /System/Volumes/Data comparten espacio: deja uno.
    out.sort_by_key(|v| v.mount.len());
    let mut seen = Vec::new();
    out.retain(|v| {
        let key = (v.total, v.available / 1_000_000_000, v.name.clone());
        if seen.contains(&key) {
            return false;
        }
        seen.push(key);
        true
    });
    out.sort_by(|a, b| b.is_system.cmp(&a.is_system).then(a.mount.cmp(&b.mount)));
    out
}

fn is_hidden_mount(m: &str) -> bool {
    (m.starts_with("/System/Volumes/") && m != "/System/Volumes/Data")
        || m.starts_with("/private/var/vm")
        || m.starts_with("/boot")
        || m.starts_with("/snap/")
        || m.starts_with("/run/")
        || m.starts_with("/dev")
        || m.starts_with("/Library/Developer/CoreSimulator")
}

pub fn physical_disks() -> Result<Vec<PhysicalDisk>, String> {
    match Os::current() {
        Os::Macos => macos::disks(),
        Os::Linux => linux::disks(),
        Os::Windows => windows::disks(),
    }
}

fn run(cmd: &str, args: &[&str]) -> Result<Vec<u8>, String> {
    let out = Command::new(cmd).args(args).output().map_err(|e| format!("{cmd}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{cmd} falló: {}", String::from_utf8_lossy(&out.stderr)));
    }
    Ok(out.stdout)
}

mod macos {
    use super::*;
    use plist::{Dictionary, Value};

    fn s(d: &Dictionary, k: &str) -> Option<String> {
        d.get(k).and_then(|v| v.as_string()).map(String::from).filter(|s| !s.is_empty())
    }
    fn n(d: &Dictionary, k: &str) -> u64 {
        d.get(k).and_then(|v| v.as_unsigned_integer()).unwrap_or(0)
    }

    pub fn disks() -> Result<Vec<PhysicalDisk>, String> {
        let raw = run("diskutil", &["list", "-plist", "physical"])?;
        let root: Value = plist::from_bytes(&raw).map_err(|e| e.to_string())?;
        let all = root
            .as_dictionary()
            .and_then(|d| d.get("AllDisksAndPartitions"))
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let mut out = Vec::new();
        for d in all.iter().filter_map(|v| v.as_dictionary()) {
            let id = s(d, "DeviceIdentifier").unwrap_or_default();
            let info: Option<Dictionary> = run("diskutil", &["info", "-plist", &id])
                .ok()
                .and_then(|b| plist::from_bytes::<Value>(&b).ok())
                .and_then(|v| v.into_dictionary());
            let mut parts = Vec::new();
            for p in d.get("Partitions").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|v| v.as_dictionary()) {
                let pid = s(p, "DeviceIdentifier").unwrap_or_default();
                let content = s(p, "Content").unwrap_or_default();
                let mut label = s(p, "VolumeName");
                let mut mount = s(p, "MountPoint");
                // Un contenedor APFS: muestra el nombre de su volumen principal.
                if content == "Apple_APFS" {
                    if let Some((l, m)) = apfs_main_volume(&pid) {
                        label = label.or(l);
                        mount = mount.or(m);
                    }
                }
                parts.push(Partition {
                    id: pid,
                    size: n(p, "Size"),
                    kind: friendly_kind(&content),
                    fs: None,
                    label,
                    mount,
                });
            }
            out.push(PhysicalDisk {
                name: info.as_ref().and_then(|i| s(i, "MediaName")).unwrap_or_else(|| id.clone()),
                internal: info.as_ref().and_then(|i| i.get("Internal")).and_then(|v| v.as_boolean()),
                ssd: info.as_ref().and_then(|i| i.get("SolidState")).and_then(|v| v.as_boolean()),
                health: info.as_ref().and_then(|i| s(i, "SMARTStatus")),
                size: n(d, "Size"),
                id,
                partitions: parts,
            });
        }
        Ok(out)
    }

    fn apfs_main_volume(container_part: &str) -> Option<(Option<String>, Option<String>)> {
        let raw = run("diskutil", &["apfs", "list", "-plist"]).ok()?;
        let v: Value = plist::from_bytes(&raw).ok()?;
        for c in v.as_dictionary()?.get("Containers")?.as_array()? {
            let c = c.as_dictionary()?;
            let stores = c.get("PhysicalStores")?.as_array()?;
            if !stores.iter().any(|st| st.as_dictionary().and_then(|d| s(d, "DeviceIdentifier")).as_deref() == Some(container_part)) {
                continue;
            }
            let vols = c.get("Volumes")?.as_array()?;
            let main = vols
                .iter()
                .filter_map(|v| v.as_dictionary())
                .find(|v| v.get("Roles").and_then(|r| r.as_array()).is_some_and(|r| r.is_empty() || r.iter().any(|x| x.as_string() == Some("Data"))))?;
            return Some((s(main, "Name"), None));
        }
        None
    }

    fn friendly_kind(content: &str) -> String {
        match content {
            "EFI" => "Arranque (EFI)",
            "Apple_APFS" => "APFS",
            "Apple_APFS_ISC" | "Apple_APFS_Recovery" => "Sistema / recuperación",
            "Apple_HFS" => "Mac OS Plus (HFS+)",
            "Microsoft Basic Data" => "Datos (FAT/exFAT/NTFS)",
            "Linux Filesystem" => "Linux",
            other => other,
        }
        .to_string()
    }
}

mod linux {
    use super::*;
    use serde_json::Value;

    pub fn disks() -> Result<Vec<PhysicalDisk>, String> {
        let raw = run("lsblk", &["-J", "-b", "-o", "NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,LABEL,MODEL,ROTA,RM,PARTTYPENAME"])?;
        let v: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for d in v["blockdevices"].as_array().into_iter().flatten().filter(|d| d["type"] == "disk") {
            let parts = d["children"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|p| Partition {
                    id: p["name"].as_str().unwrap_or("").into(),
                    size: num(&p["size"]),
                    kind: p["parttypename"].as_str().unwrap_or("Partición").into(),
                    fs: p["fstype"].as_str().map(String::from),
                    label: p["label"].as_str().map(String::from),
                    mount: p["mountpoint"].as_str().map(String::from),
                })
                .collect();
            out.push(PhysicalDisk {
                id: d["name"].as_str().unwrap_or("").into(),
                name: d["model"].as_str().map(|s| s.trim().to_string()).unwrap_or_else(|| d["name"].as_str().unwrap_or("").into()),
                size: num(&d["size"]),
                internal: Some(!flag(&d["rm"])),
                ssd: Some(!flag(&d["rota"])),
                health: None,
                partitions: parts,
            });
        }
        Ok(out)
    }

    fn num(v: &Value) -> u64 {
        v.as_u64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0)
    }
    fn flag(v: &Value) -> bool {
        v.as_bool().unwrap_or_else(|| v.as_str() == Some("1") || v.as_u64() == Some(1))
    }
}

mod windows {
    use super::*;
    use serde_json::Value;

    pub fn disks() -> Result<Vec<PhysicalDisk>, String> {
        let script = "$d=Get-Disk|Select Number,FriendlyName,Size,HealthStatus,BusType,@{n='Media';e={(Get-PhysicalDisk -DeviceNumber $_.Number -EA SilentlyContinue).MediaType}};\
                      $p=Get-Partition|Select DiskNumber,PartitionNumber,DriveLetter,Size,Type,@{n='FS';e={(Get-Volume -Partition $_ -EA SilentlyContinue).FileSystem}},@{n='Label';e={(Get-Volume -Partition $_ -EA SilentlyContinue).FileSystemLabel}};\
                      @{disks=@($d);parts=@($p)}|ConvertTo-Json -Depth 4 -Compress";
        let raw = run("powershell", &["-NoProfile", "-NonInteractive", "-Command", script])?;
        let v: Value = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
        let parts = v["parts"].as_array().cloned().unwrap_or_default();
        let mut out = Vec::new();
        for d in v["disks"].as_array().into_iter().flatten() {
            let num = d["Number"].as_u64().unwrap_or(0);
            let partitions = parts
                .iter()
                .filter(|p| p["DiskNumber"].as_u64() == Some(num))
                .map(|p| {
                    let letter = p["DriveLetter"].as_str().filter(|s| !s.trim().is_empty() && *s != "\u{0}");
                    Partition {
                        id: format!("{}:{}", num, p["PartitionNumber"]),
                        size: p["Size"].as_u64().unwrap_or(0),
                        kind: p["Type"].as_str().unwrap_or("Partición").into(),
                        fs: p["FS"].as_str().map(String::from),
                        label: p["Label"].as_str().map(String::from).filter(|s| !s.is_empty()),
                        mount: letter.map(|l| format!("{l}:\\")),
                    }
                })
                .collect();
            out.push(PhysicalDisk {
                id: format!("Disco {num}"),
                name: d["FriendlyName"].as_str().unwrap_or("Disco").into(),
                size: d["Size"].as_u64().unwrap_or(0),
                internal: d["BusType"].as_str().map(|b| b != "USB"),
                ssd: d["Media"].as_str().map(|m| m == "SSD"),
                health: d["HealthStatus"].as_str().map(String::from),
                partitions,
            });
        }
        Ok(out)
    }
}

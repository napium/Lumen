//! Read-Only USB-HID Discovery für bekannte RGB-Hersteller.

use crate::{board, dualsense, h150i, nodecore};
use hidapi::HidApi;
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize)]
pub struct UnknownHidDevice {
    pub vendor: String,
    pub vid: String,
    pub pid: String,
    pub product: String,
    pub interface: i32,
    pub via_raw_hid: bool,
}

fn vendor_name(vid: u16) -> Option<&'static str> {
    match vid {
        0x1B1C => Some("Corsair"),
        0x048D => Some("Gigabyte (ITE)"),
        0x0B05 => Some("ASUS Aura"),
        0x1462 => Some("MSI Mystic Light"),
        0x26CE => Some("ASRock Polychrome"),
        0x1E71 => Some("NZXT"),
        0x0CF2 => Some("Lian Li"),
        0x1532 => Some("Razer"),
        0x046D => Some("Logitech"),
        0x054C => Some("Sony"),
        0x1038 => Some("SteelSeries"),
        0x2516 => Some("Cooler Master"),
        0x0C70 => Some("Aquacomputer"),
        0x31E3 => Some("Wooting"),
        0xCB00 => Some("0xCB (QMK/Vial)"),
        _ => None,
    }
}

fn is_handled_usb(vid: u16, pid: u16, upage: u16, usage: u16) -> bool {
    if vid == 0x048D && board::PIDS.contains(&pid) {
        return true;
    }
    if vid == 0x1B1C && (nodecore::PIDS.contains(&pid) || h150i::PIDS.contains(&pid)) {
        return true;
    }
    if vid == 0x054C && dualsense::PIDS.contains(&pid) {
        return true;
    }
    if upage == 0xFF60 && usage == 0x0061 {
        return true;
    }
    false
}

/// Listet per reinem Read-Only-HID-Scan erkannte RGB-USB-Geräte ohne integrierten Treiber.
pub fn enumerate_unknown_rgb_hid(active_via_vid_pids: &[(u16, u16)]) -> Vec<UnknownHidDevice> {
    let Ok(api) = HidApi::new() else {
        return Vec::new();
    };
    let mut handled_pairs: BTreeSet<(u16, u16)> = active_via_vid_pids.iter().copied().collect();
    for d in api.device_list() {
        if is_handled_usb(d.vendor_id(), d.product_id(), d.usage_page(), d.usage()) {
            handled_pairs.insert((d.vendor_id(), d.product_id()));
        }
    }

    let mut seen: BTreeSet<(u16, u16, i32)> = BTreeSet::new();
    let mut out = Vec::new();
    for d in api.device_list() {
        let vid = d.vendor_id();
        let pid = d.product_id();
        let Some(vendor) = vendor_name(vid) else {
            continue;
        };
        if handled_pairs.contains(&(vid, pid)) {
            continue;
        }
        let iface = d.interface_number();
        if !seen.insert((vid, pid, iface)) {
            continue;
        }
        let product = d
            .product_string()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Unbekanntes USB-HID Gerät")
            .to_string();
        out.push(UnknownHidDevice {
            vendor: vendor.to_string(),
            vid: format!("0x{vid:04X}"),
            pid: format!("0x{pid:04X}"),
            product,
            interface: iface,
            via_raw_hid: d.usage_page() == 0xFF60 && d.usage() == 0x0061,
        });
    }
    out
}

use rgb_core::vialrgb::VialRgb;
use rgb_core::Device;
use std::{thread::sleep, time::Duration};

// Gibt die Firmware-Positionen aller LEDs aus und leuchtet sie nacheinander weiß auf.
fn main() {
    let mut d = match VialRgb::open_any() {
        Ok(d) => d,
        Err(e) => {
            println!("open: {e:#}");
            return;
        }
    };
    let n = d.led_count();
    println!("{n} LEDs");
    for (i, (x, y, f)) in d.raw_led_info().iter().enumerate() {
        println!("LED {i:2}: x={x:3} y={y:3} flags=0x{f:02X}");
    }
    for i in 0..n {
        let mut c = vec![(0u8, 0u8, 0u8); n];
        c[i] = (255, 255, 255);
        let _ = d.show_colors(&c);
        println!("LED {i} leuchtet");
        sleep(Duration::from_secs(2));
    }
    let _ = d.close();
}

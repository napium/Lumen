use std::{thread::sleep, time::Duration};

fn show(s: &rgb_core::superio::SuperIo, tag: &str, idx: usize) {
    match s.snapshot() {
        Ok(snap) => {
            let f = &snap.fans[idx];
            println!("{tag}: Fan{} rpm={:?} duty={:?}% manual={}", idx + 1, f.rpm, f.duty_pct, f.manual);
        }
        Err(e) => println!("{tag}: snapshot {e}"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut s = match rgb_core::superio::SuperIo::open() {
        Ok(s) => s,
        Err(e) => {
            println!("open: {e:#}");
            return;
        }
    };
    if args.len() >= 3 {
        // superio_probe <kanal 1-6> <prozent>: setzt kurz, liest zurueck, gibt wieder frei
        let idx: usize = args[1].parse::<usize>().unwrap_or(3) - 1;
        let pct: u8 = args[2].parse().unwrap_or(50);
        show(&s, "vorher", idx);
        println!("set_manual: {:?}", s.set_manual(idx, pct));
        for t in 1..=4 {
            sleep(Duration::from_secs(2));
            show(&s, &format!("nach {}s", t * 2), idx);
        }
        s.restore(idx);
        for t in 1..=3 {
            sleep(Duration::from_secs(2));
            show(&s, &format!("frei {}s", t * 2), idx);
        }
        return;
    }
    println!("{}", s.dump());
}

//! GPU-Auslastung über die Windows-Leistungsindikatoren (PDH), ohne Hilfsprozess.

#[repr(C)]
#[derive(Clone, Copy)]
struct CounterItem {
    name: *const u16,
    status: u32,
    value: f64,
}

#[link(name = "pdh")]
extern "system" {
    fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut isize) -> u32;
    fn PdhAddEnglishCounterW(query: isize, path: *const u16, user: usize, counter: *mut isize) -> u32;
    fn PdhCollectQueryData(query: isize) -> u32;
    fn PdhGetFormattedCounterArrayW(counter: isize, format: u32, size: *mut u32, count: *mut u32, items: *mut CounterItem) -> u32;
    fn PdhCloseQuery(query: isize) -> u32;
}

const PDH_FMT_DOUBLE: u32 = 0x200;
const PDH_MORE_DATA: u32 = 0x8000_07D2;

pub struct GpuLoad {
    query: isize,
    counter: isize,
    buffer: Vec<CounterItem>,
}

impl GpuLoad {
    pub fn open() -> Option<Self> {
        let path: Vec<u16> = "\\GPU Engine(*)\\Utilization Percentage\0".encode_utf16().collect();
        let (mut query, mut counter) = (0isize, 0isize);
        if unsafe { PdhOpenQueryW(std::ptr::null(), 0, &mut query) } != 0 {
            return None;
        }
        let mut load = Self { query, counter: 0, buffer: Vec::new() };
        if unsafe { PdhAddEnglishCounterW(query, path.as_ptr(), 0, &mut counter) } != 0 {
            return None;
        }
        // Auslastung ist eine Rate; dafür braucht es eine erste Messung als Ausgangspunkt
        unsafe { PdhCollectQueryData(query) };
        load.counter = counter;
        Some(load)
    }

    /// Summe aller Engines in Prozent seit der letzten Messung; `None` bei einem Fehler.
    pub fn sample(&mut self) -> Option<f64> {
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return None;
        }
        // Die Zahl der Engines ändert sich mit den laufenden Prozessen
        for _ in 0..3 {
            let mut size = (self.buffer.len() * std::mem::size_of::<CounterItem>()) as u32;
            let mut count = 0u32;
            let items = if self.buffer.is_empty() { std::ptr::null_mut() } else { self.buffer.as_mut_ptr() };
            let status = unsafe { PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, items) };
            match status {
                PDH_MORE_DATA => {
                    // Der Puffer nimmt hinter den Einträgen auch deren Namen auf
                    let len = (size as usize).div_ceil(std::mem::size_of::<CounterItem>()) + 16;
                    self.buffer = vec![CounterItem { name: std::ptr::null(), status: 0, value: 0.0 }; len];
                }
                0 => {
                    let valid = self.buffer.iter().take(count as usize).filter(|i| i.status <= 1);
                    return Some(valid.map(|i| i.value).sum());
                }
                // Noch keine Werte (z. B. neu gestartete Prozesse)
                _ => return Some(0.0),
            }
        }
        Some(0.0)
    }
}

impl Drop for GpuLoad {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "Vergleich von Hand: zehn Messungen ausgeben"]
    fn print_gpu_load() {
        let mut load = GpuLoad::open().unwrap();
        for _ in 0..10 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            println!("GPU-Last: {:.1} %", load.sample().unwrap());
        }
    }

    #[test]
    fn reads_gpu_engines() {
        let mut load = GpuLoad::open().expect("Leistungsindikator für die GPU fehlt");
        std::thread::sleep(std::time::Duration::from_millis(200));
        let percent = load.sample().unwrap();
        println!("GPU-Last: {percent:.1} %");
        assert!(percent.is_finite() && percent >= 0.0);
    }
}

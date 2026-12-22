//! What the launcher asks about the PC: the graphics card, its memory, the monitor, a game already open.

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, IDXGIAdapter1, IDXGIFactory6};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClientRect, GetSystemMetrics, GetWindowThreadProcessId, IsWindowVisible, SM_CXSCREEN, SM_CYSCREEN};
use windows::core::BOOL;

/// The card the game runs on.
#[derive(Clone, Debug, Default)]
pub struct Pc {
    pub gpu: String,
    pub vram_mb: u64,
}

impl Pc {
    /// The first card in Windows' order of the fast ones, as the game picks it.
    pub fn read() -> Pc {
        // SAFETY: plain COM calls; every adapter is released when dropped.
        unsafe {
            let Ok(factory) = CreateDXGIFactory1::<IDXGIFactory6>() else { return Pc::default() };
            for i in 0.. {
                let Ok(adapter) = factory.EnumAdapterByGpuPreference::<IDXGIAdapter1>(i, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE) else { break };
                let Ok(desc) = adapter.GetDesc1() else { continue };
                if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                    continue;
                }
                let end = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
                return Pc { gpu: String::from_utf16_lossy(&desc.Description[..end]), vram_mb: (desc.DedicatedVideoMemory as u64) >> 20 };
            }
        }
        Pc::default()
    }

    /// A card with DLSS. One that could not be read counts as one: the game says so itself when it is not.
    pub fn rtx(&self) -> bool {
        self.gpu.is_empty() || (self.gpu.contains("NVIDIA") && self.gpu.contains("RTX"))
    }

    /// DLSS frame generation runs on RTX 40 cards and newer (and the workstation cards of their time).
    pub fn dlss_frame_generation(&self) -> bool {
        if self.gpu.is_empty() || self.gpu.contains("Ada") || self.gpu.contains("Blackwell") {
            return self.rtx();
        }
        let number = self.gpu.split_whitespace().find_map(|w| w.trim_end_matches(char::is_alphabetic).parse::<u32>().ok().filter(|n| *n >= 1000));
        self.rtx() && !self.gpu.contains("Quadro") && number.is_some_and(|n| (4_000..10_000).contains(&n))
    }

    /// How much of the card the game may fill (MB), leaving room for Windows and what else is open.
    pub fn card_budget_mb(&self) -> &'static str {
        if self.vram_mb == 0 {
            return "8000";
        }
        match (self.vram_mb + 512) / 1024 {
            0..=6 => "5200",
            7..=8 => "6800",
            9..=10 => "8200",
            11..=12 => "9600",
            13..=16 => "12800",
            17..=20 => "16000",
            _ => "20000",
        }
    }

    /// How much of it textures may fill (MB), on cards smaller than these settings are made for: far
    /// textures go blurry first then, not the player's face.
    pub fn stream_budget_mb(&self) -> Option<&'static str> {
        match self.vram_mb {
            1..=6_656 => Some("2560"),
            6_657..=8_704 => Some("3584"),
            8_705..=9_727 => Some("5120"),
            _ => None,
        }
    }
}

/// The main monitor's size in pixels (the process is DPI aware by then).
pub fn monitor() -> (u32, u32) {
    // SAFETY: plain queries.
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    (w.max(0) as u32, h.max(0) as u32)
}

/// Whether a program called `name` runs.
pub fn runs(name: &str) -> bool {
    // SAFETY: a snapshot of ours, closed below; the entry's size is set as the call asks.
    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut found = false;
        let mut more = Process32FirstW(snapshot, &mut entry).is_ok();
        while more && !found {
            let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(0);
            found = String::from_utf16_lossy(&entry.szExeFile[..end]).eq_ignore_ascii_case(name);
            more = Process32NextW(snapshot, &mut entry).is_ok();
        }
        let _ = CloseHandle(snapshot);
        found
    }
}

/// Whether the process `id` shows a window of some size.
pub fn shows_a_window(id: u32) -> bool {
    struct Asked {
        id: u32,
        found: bool,
    }
    unsafe extern "system" fn each(window: HWND, asked: LPARAM) -> BOOL {
        // SAFETY: `asked` is the caller's, alive for the whole enumeration.
        unsafe {
            let asked = &mut *(asked.0 as *mut Asked);
            let mut of = 0;
            GetWindowThreadProcessId(window, Some(&mut of));
            if of == asked.id && IsWindowVisible(window).as_bool() {
                let mut rect = RECT::default();
                asked.found |= GetClientRect(window, &mut rect).is_ok() && rect.right >= 640 && rect.bottom >= 360;
            }
            (!asked.found).into()
        }
    }
    let mut asked = Asked { id, found: false };
    // SAFETY: the callback only touches `asked`; it stops early by returning false, which is no error.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut asked as isize)) };
    asked.found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_is_known_by_its_name() {
        let of = |gpu: &str| Pc { gpu: gpu.to_owned(), vram_mb: 8_000 };
        for (gpu, rtx, frames) in [
            ("NVIDIA GeForce RTX 5070 Ti", true, true),
            ("NVIDIA GeForce RTX 4060 Laptop GPU", true, true),
            ("NVIDIA RTX 6000 Ada Generation", true, true),
            ("NVIDIA GeForce RTX 3080", true, false),
            ("NVIDIA GeForce RTX 2060 SUPER", true, false),
            ("NVIDIA Quadro RTX 4000", true, false),
            ("NVIDIA GeForce GTX 1080 Ti", false, false),
            ("AMD Radeon RX 7900 XTX", false, false),
            ("Intel(R) Arc(TM) B580 Graphics", false, false),
        ] {
            assert_eq!((of(gpu).rtx(), of(gpu).dlss_frame_generation()), (rtx, frames), "{gpu}");
        }
    }

    #[test]
    fn budgets_follow_the_memory() {
        let of = |vram_mb| Pc { gpu: String::new(), vram_mb };
        assert_eq!((of(15_907).card_budget_mb(), of(15_907).stream_budget_mb()), ("12800", None));
        assert_eq!((of(16_303).card_budget_mb(), of(24_564).card_budget_mb()), ("12800", "20000"));
        assert_eq!((of(8_188).card_budget_mb(), of(8_188).stream_budget_mb()), ("6800", Some("3584")));
        assert_eq!((of(0).card_budget_mb(), of(0).stream_budget_mb()), ("8000", None));
    }
}

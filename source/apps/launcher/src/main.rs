//! The launcher: one window in the style of the menu in the game (F10), with the resolution and PLAY.
//! Everything else starts as this build sets it (`ours`), and as F10 changed it since.
//!
//! With `--start` or `--dry-run` it has no window: for starting the game from scripts.
#![windows_subsystem = "windows"]

mod files;
mod gfx;
mod launch;
mod ours;
mod pc;
mod scene;
mod ui;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Instant;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, GetDpiForWindow, SetProcessDpiAwarenessContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::Shell::{FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Result, w};

use launch::Plan;
use ui::{After, App, Fonts};

/// The window's size at 100 %.
const SIZE: (f32, f32) = (640.0, 372.0);

/// What the command line asks for.
#[derive(Default, Debug, PartialEq)]
struct Asked {
    start: bool,
    dry: bool,
    data: Option<PathBuf>,
    exe: Option<String>,
    log: Option<PathBuf>,
    env_files: Vec<PathBuf>,
    set: Vec<(String, String)>,
}

const HELP: &str = "\
LarpClubSandwich                     the launcher
LarpClubSandwich --start [options]   starts the game without a window and prints its process id
LarpClubSandwich --dry-run [options] prints the environment and the command line, starts nothing

  --set key=value    a setting in the data folder, by its name in settings.ini (again for more)
  --env-file file    NAME = value lines set after env.ini (again for more)
  --data folder      settings and saves, data without it
  --exe name         the program in bin, larp.exe without it
  --log file         the game's log, logs\\play.log without it";

fn read_arguments(args: impl IntoIterator<Item = String>) -> std::result::Result<Asked, String> {
    let mut asked = Asked::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut value = || args.next().filter(|v| !v.is_empty()).ok_or(format!("{arg} needs a value\n\n{HELP}"));
        match arg.as_str() {
            "--start" => asked.start = true,
            "--dry-run" => asked.dry = true,
            "--data" => asked.data = Some(value()?.into()),
            "--exe" => asked.exe = Some(value()?),
            "--log" => asked.log = Some(value()?.into()),
            "--env-file" => asked.env_files.push(value()?.into()),
            "--set" => {
                let pair = value()?;
                let (key, to) = pair.split_once('=').ok_or(format!("--set {pair}: key=value"))?;
                asked.set.push((key.trim().to_ascii_lowercase(), to.trim().to_owned()));
            }
            _ => return Err(format!("{arg}?\n\n{HELP}")),
        }
    }
    Ok(asked)
}

/// The folder with `bin` in it: the launcher's own, or the one above when it is started from `target`.
fn root() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.ancestors().skip(1).find(|d| d.join("bin").is_dir() && d.join("env.example.ini").is_file()).or(exe.parent()).unwrap_or(Path::new(".")).to_owned()
}

fn plan(asked: &Asked) -> Plan {
    let root = root();
    let full = |p: &PathBuf| std::path::absolute(p).unwrap_or_else(|_| p.clone());
    Plan {
        game: PathBuf::new(),
        data: asked.data.as_ref().map_or_else(|| root.join("data"), full),
        exe: asked.exe.clone().unwrap_or_else(|| "larp.exe".to_owned()),
        log: asked.log.as_ref().map_or_else(|| root.join("logs").join("play.log"), full),
        cache: files::cache_dir(&root),
        env_files: std::iter::once(root.join("env.ini")).chain(asked.env_files.iter().map(full)).collect(),
        root,
    }
}

/// A start without a window.
fn headless(asked: &Asked) -> std::result::Result<String, String> {
    let mut plan = plan(asked);
    let pc = pc::Pc::read();
    plan.game = files::game_dir(&plan.root).ok_or("the game's folder isn't known: start the launcher once, or write it into game-dir.txt")?;
    let mut files = files::Files::open(&plan.data, &pc, !asked.dry).map_err(|e| e.to_string())?;
    for (key, to) in &asked.set {
        files.set(key, to);
    }
    if asked.dry {
        let mut out: Vec<String> = plan.environment(&files, &pc).map_err(|e| e.to_string())?.into_iter().filter(|e| !e.1.is_empty()).map(|(k, v)| format!("{k}={v}")).collect();
        out.push(format!("CMD {} {}", plan.root.join("bin").join(&plan.exe).display(), plan.arguments().join(" ")));
        return Ok(out.join("\n"));
    }
    if !asked.set.is_empty() {
        files.save().map_err(|e| e.to_string())?;
    }
    let game = plan.start(&files, &pc).map_err(|e| e.to_string())?;
    Ok(format!("started {} as process {}, log {}", plan.exe, game.id(), plan.log.display()))
}

/// What the window was told since the last frame.
enum Said {
    Pointer(f32, f32),
    Button(imgui::MouseButton, bool),
    Wheel(f32),
    Key(u16, bool),
    Dpi,
    Size,
    Gone,
}

thread_local! {
    static SAID: RefCell<Vec<Said>> = const { RefCell::new(Vec::new()) };
}
/// The title bar's height in pixels: the window is moved by it, but for the close box at its right.
static TITLE: AtomicI32 = AtomicI32::new(24);

fn say(said: Said) {
    SAID.with_borrow_mut(|s| s.push(said));
}

unsafe extern "system" fn window_said(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let (x, y) = ((l.0 & 0xffff) as i16, (l.0 >> 16 & 0xffff) as i16);
    // SAFETY: plain window calls with the handle this procedure is called for.
    unsafe {
        match message {
            WM_NCHITTEST => {
                let mut at = POINT { x: i32::from(x), y: i32::from(y) };
                let mut rect = RECT::default();
                let _ = ScreenToClient(window, &mut at);
                let _ = GetClientRect(window, &mut rect);
                let title = TITLE.load(Ordering::Relaxed);
                let caption = at.y >= 0 && at.y < title && at.x < rect.right - title * 3 / 2;
                return LRESULT(if caption { HTCAPTION } else { HTCLIENT } as isize);
            }
            WM_MOUSEMOVE => {
                let mut leave = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: window, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut leave);
                say(Said::Pointer(f32::from(x), f32::from(y)));
            }
            WM_NCMOUSEMOVE | WM_MOUSELEAVE => say(Said::Pointer(-1.0e6, -1.0e6)),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                SetCapture(window);
                say(Said::Pointer(f32::from(x), f32::from(y)));
                say(Said::Button(imgui::MouseButton::Left, true));
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                say(Said::Button(imgui::MouseButton::Left, false));
            }
            WM_MOUSEWHEEL => say(Said::Wheel(f32::from((w.0 >> 16 & 0xffff) as i16) / 120.0)),
            WM_KEYDOWN | WM_KEYUP => say(Said::Key(w.0 as u16, message == WM_KEYDOWN)),
            WM_SIZE if w.0 != SIZE_MINIMIZED as usize => say(Said::Size),
            WM_DPICHANGED => {
                let to = &*(l.0 as *const RECT);
                let _ = SetWindowPos(window, None, to.left, to.top, to.right - to.left, to.bottom - to.top, SWP_NOZORDER | SWP_NOACTIVATE);
                say(Said::Dpi);
            }
            WM_CLOSE => say(Said::Gone),
            WM_ERASEBKGND => return LRESULT(1),
            _ => return DefWindowProcW(window, message, w, l),
        }
    }
    LRESULT(0)
}

fn key_of(vk: u16) -> Option<imgui::Key> {
    use imgui::Key as K;
    Some(match vk {
        0x09 => K::Tab,
        0x0D => K::Enter,
        0x1B => K::Escape,
        0x20 => K::Space,
        0x25 => K::LeftArrow,
        0x26 => K::UpArrow,
        0x27 => K::RightArrow,
        0x28 => K::DownArrow,
        _ => return None,
    })
}

fn make_window() -> Result<HWND> {
    // SAFETY: a class and a window of ours; the strings are static.
    unsafe {
        let module = GetModuleHandleW(None)?;
        let icon = LoadImageW(Some(module.into()), windows::core::PCWSTR(1 as *const u16), IMAGE_ICON, 0, 0, LR_DEFAULTSIZE).map(|i| HICON(i.0)).unwrap_or_default();
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_said),
            hInstance: module.into(),
            hIcon: icon,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("larp-club-sandwich-launcher"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let scale = GetDpiForSystem() as f32 / 96.0;
        let (wide, high) = ((SIZE.0 * scale).round() as i32, (SIZE.1 * scale).round() as i32);
        let (across, down) = pc::monitor();
        let window = CreateWindowExW(
            WS_EX_APPWINDOW,
            class.lpszClassName,
            w!("larp-club-sandwich"),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            (across as i32 - wide) / 2,
            (down as i32 - high) / 2,
            wide,
            high,
            None,
            None,
            Some(module.into()),
            None,
        )?;
        // Windows 11's round corners and the shadow of a window with a frame.
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(window, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), size_of_val(&round) as u32);
        let _ = DwmExtendFrameIntoClientArea(window, &MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 0, cyBottomHeight: 1 });
        Ok(window)
    }
}

/// Windows' own folder picker.
fn browse(window: HWND) -> Option<PathBuf> {
    // SAFETY: COM is set up in `main`; the name Windows gives is freed after it is copied.
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog.SetOptions(dialog.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        dialog.SetTitle(w!("The folder with game_scarlett_master.exe in it")).ok()?;
        dialog.Show(Some(window)).ok()?;
        let name = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let folder = PathBuf::from(String::from_utf16_lossy(name.as_wide()));
        CoTaskMemFree(Some(name.0.cast()));
        Some(folder)
    }
}

/// Letters of folder names and of Windows' own messages: Latin with its accents, Greek and Cyrillic.
static LETTERS: [u32; 9] = [0x20, 0x24f, 0x370, 0x52f, 0x1e00, 0x1eff, 0x2010, 0x2122, 0];
/// The same without what the bitmap font has.
static MORE_LETTERS: [u32; 9] = [0x100, 0x24f, 0x370, 0x52f, 0x1e00, 0x1eff, 0x2010, 0x2122, 0];

/// The look's font for the text and a bigger one, for a window `scale` times its size at 100 %.
fn make_fonts(context: &mut imgui::Context, gfx: &mut gfx::Gfx, look: &larp_look::Look, scale: f32) -> Result<Fonts> {
    use imgui::{FontConfig, FontGlyphRanges, FontSource};
    let file = larp_look::Look::font_file(look.font);
    let more = if file.is_none() { larp_look::Look::font_named("segoeui.ttf") } else { None };
    // Dear ImGui's bitmap font is sharp at whole multiples of its 13 pixels only.
    let fit = |px: f32| if file.is_some() { px.round().max(8.0) } else { (px / 13.0).round().max(1.0) * 13.0 };
    let fonts = context.fonts();
    fonts.clear();
    // The menu's size as far as this window has room for it.
    let small = fit((look.font_px * scale * 1.15).clamp(10.0, 19.0 * scale));
    let config = |size_pixels: f32, letters: &'static [u32]| Some(FontConfig { size_pixels, oversample_h: 2, glyph_ranges: FontGlyphRanges::from_slice(letters), ..Default::default() });
    let mut sources = vec![match &file {
        Some(data) => FontSource::TtfData { data, size_pixels: small, config: config(small, &LETTERS) },
        None => FontSource::DefaultFontData { config: Some(FontConfig { size_pixels: small, oversample_h: 1, ..Default::default() }) },
    }];
    if let Some(data) = &more {
        sources.push(FontSource::TtfData { data, size_pixels: small, config: config(small, &MORE_LETTERS) });
    }
    let text = fonts.add_font(&sources);
    let px = fit(small * 2.0);
    let big = fonts.add_font(&[match &file {
        Some(data) => FontSource::TtfData { data, size_pixels: px, config: Some(FontConfig { size_pixels: px, oversample_h: 2, ..Default::default() }) },
        None => FontSource::DefaultFontData { config: Some(FontConfig { size_pixels: px, oversample_h: 1, ..Default::default() }) },
    }]);
    let atlas = fonts.build_rgba32_texture();
    gfx.set_atlas(atlas.width, atlas.height, atlas.data)?;
    fonts.tex_id = imgui::TextureId::from(1);
    Ok(Fonts { text, big })
}

fn show(asked: &Asked) -> Result<()> {
    let window = make_window()?;
    let mut gfx = gfx::Gfx::new(window)?;
    let mut plan = plan(asked);
    let game = files::game_dir(&plan.root);
    plan.game = game.clone().unwrap_or_default();
    let mut app = App::new(plan, pc::Pc::read(), game);
    let look = app.look();
    let mut context = imgui::Context::create();
    context.set_ini_filename(None);
    context.set_log_filename(None);
    context.io_mut().config_flags.insert(imgui::ConfigFlags::NAV_ENABLE_KEYBOARD);
    context.io_mut().backend_flags.insert(imgui::BackendFlags::RENDERER_HAS_VTX_OFFSET);
    look.apply(context.style_mut());
    // The menu may let the game show through; here is nothing behind it.
    context.style_mut().alpha = 1.0;
    // SAFETY: the window is ours and lives until the end.
    let scale_of = || unsafe { GetDpiForWindow(window) }.max(96) as f32 / 96.0;
    let mut fonts = make_fonts(&mut context, &mut gfx, &look, scale_of())?;
    let mut last = Instant::now();
    // SAFETY: the message loop of the thread that made the window.
    unsafe {
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        loop {
            // In front at the monitor's pace; behind other windows a few frames a second are enough.
            let front = GetForegroundWindow() == window && !IsIconic(window).as_bool();
            if !front {
                MsgWaitForMultipleObjects(None, false, 100, QS_ALLINPUT);
            }
            let mut message = MSG::default();
            while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            let io = context.io_mut();
            let (mut dpi, mut size, mut gone) = (false, false, false);
            for said in SAID.take() {
                match said {
                    Said::Pointer(x, y) => io.add_mouse_pos_event([x, y]),
                    Said::Button(button, down) => io.add_mouse_button_event(button, down),
                    Said::Wheel(by) => io.add_mouse_wheel_event([0.0, by]),
                    Said::Key(vk, down) => {
                        if let Some(key) = key_of(vk) {
                            io.add_key_event(key, down);
                        }
                    }
                    Said::Dpi => dpi = true,
                    Said::Size => size = true,
                    Said::Gone => gone = true,
                }
            }
            if gone {
                return Ok(());
            }
            if IsIconic(window).as_bool() {
                if app.follow() {
                    return Ok(());
                }
                continue;
            }
            if dpi {
                fonts = make_fonts(&mut context, &mut gfx, &look, scale_of())?;
            }
            if size || dpi {
                gfx.resized()?;
            }
            let mut rect = RECT::default();
            GetClientRect(window, &mut rect)?;
            let (wide, high) = (rect.right.max(1) as u32, rect.bottom.max(1) as u32);
            let io = context.io_mut();
            io.display_size = [wide as f32, high as f32];
            io.delta_time = last.elapsed().as_secs_f32().clamp(1.0e-4, 0.25);
            last = Instant::now();
            let mut title = TITLE.load(Ordering::Relaxed) as f32;
            let ui = context.new_frame();
            let after = {
                let _font = ui.push_font(fonts.text);
                app.frame(ui, &look, &fonts, (wide as f32, high as f32), &mut title)
            };
            TITLE.store(title as i32, Ordering::Relaxed);
            gfx.draw(context.render(), (wide, high))?;
            match after {
                After::Stay => {}
                After::Close => return Ok(()),
                After::Browse => {
                    if let Some(folder) = browse(window) {
                        app.picked(folder);
                    }
                    // The click that opened the picker ended in its window.
                    context.io_mut().add_mouse_button_event(imgui::MouseButton::Left, false);
                    last = Instant::now();
                }
            }
        }
    }
}

fn tell(text: &str) {
    let text = windows::core::HSTRING::from(text);
    // SAFETY: a plain message box; the strings live through the call.
    unsafe { MessageBoxW(None, &text, w!("larp-club-sandwich"), MB_ICONWARNING) };
}

fn main() {
    // SAFETY: before any window of ours; COM for the folder picker.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    if std::env::args().len() > 1 {
        // SAFETY: plain calls. A program with windows has no console, so one it was typed into is
        // taken, unless its output goes somewhere already.
        unsafe {
            if GetStdHandle(STD_OUTPUT_HANDLE).map_or(true, |h| h.is_invalid()) {
                let _ = AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }
    let asked = match read_arguments(std::env::args().skip(1)) {
        Ok(asked) => asked,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(2);
        }
    };
    if asked.start || asked.dry {
        match headless(&asked) {
            Ok(said) => println!("{said}"),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if let Err(e) = show(&asked) {
        tell(&format!("The launcher's window failed: {e}"));
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_is_read() {
        let of = |line: &str| read_arguments(line.split(' ').map(str::to_owned));
        let asked = of("--start --set Bvh_Quality=high --set pom_quality=low --env-file a.env --exe larp-test.exe").unwrap();
        assert!(asked.start && !asked.dry);
        assert_eq!(asked.set, [("bvh_quality".to_owned(), "high".to_owned()), ("pom_quality".to_owned(), "low".to_owned())]);
        assert_eq!((asked.env_files.len(), asked.exe.as_deref()), (1, Some("larp-test.exe")));
        assert!(of("--what").is_err() && of("--set x").is_err() && of("--data").is_err());
    }
}

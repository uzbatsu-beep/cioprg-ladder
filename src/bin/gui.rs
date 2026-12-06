//! `ladder-gui` — окно просмотра и анализа Ladder Yaskawa.
//!
//! Интерфейс приближен к Yaskawa Ladder Editor 32: слева список строк
//! (Ladder Preview), в центре схема выбранной строки, справа — информация о
//! выбранном элементе и справка по инструкции, снизу — исходные мнемоники.
//!
//! Рисование — GDI, без браузерного движка и без внешних крейтов; сборка MinGW.

#![cfg_attr(windows, windows_subsystem = "windows")]

// This is the actual Legacy export write path, also tested outside Win32.
#[cfg(any(windows, test))]
fn write_signals_csv(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(text.as_bytes())
}

#[cfg(windows)]
#[deny(unreachable_patterns)]
mod app {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::ptr::{null, null_mut};

    use cioprg_ladder::instr::{self, Lang, Role};
    use cioprg_ladder::layout::{layout_rung, Prim, CONTACT_W, COIL_W, ROW_H};
    use cioprg_ladder::model::{Out, Program};
    use cioprg_ladder::names::Names;
    use cioprg_ladder::notes::Notes;
    use cioprg_ladder::search::{self, Hit};
    use cioprg_ladder::signals::Index;
    use cioprg_ladder::theme::{Colors, Mode, Palette, Settings};

    // ---------------------------------------------------------------- win32

    type Hwnd = *mut c_void;
    type Hdc = *mut c_void;
    type Hfont = *mut c_void;
    type Hbrush = *mut c_void;
    type Hpen = *mut c_void;
    type Hmenu = *mut c_void;

    const CLASS_NAME: &str = "CioprgLadderWindow";
    /// Версия сборки — видна в заголовке окна и в «О программе».
    const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

    const WM_NCCREATE: u32 = 0x0081;
    const WM_NCDESTROY: u32 = 0x0082;
    const WM_CREATE: u32 = 0x0001;
    const WM_DESTROY: u32 = 0x0002;
    const WM_CLOSE: u32 = 0x0010;
    const WM_SIZE: u32 = 0x0005;
    const WM_PAINT: u32 = 0x000F;
    const WM_COMMAND: u32 = 0x0111;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_CONTEXTMENU: u32 = 0x007B;
    const WM_SETTINGCHANGE: u32 = 0x001A;
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_DRAWITEM: u32 = 0x002B;
    const WM_MEASUREITEM: u32 = 0x002C;
    const WM_MOUSELEAVE: u32 = 0x02A3;
    const WM_LBUTTONDOWN: u32 = 0x0201;
    const WM_MOUSEWHEEL: u32 = 0x020A;
    const WM_MOUSEMOVE: u32 = 0x0200;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_MBUTTONDOWN: u32 = 0x0207;
    const WM_MBUTTONUP: u32 = 0x0208;
    const SPLIT_GRAB: i32 = 4;

    const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
    const WS_VISIBLE: u32 = 0x1000_0000;
    const WS_CHILD: u32 = 0x4000_0000;
    const WS_VSCROLL: u32 = 0x0020_0000;
    const WS_BORDER: u32 = 0x0080_0000;
    const WS_TABSTOP: u32 = 0x0001_0000;
    const WS_POPUP: u32 = 0x8000_0000;
    const WS_CAPTION: u32 = 0x00C0_0000;
    const WS_SYSMENU: u32 = 0x0008_0000;

    const ES_LEFT: u32 = 0x0000;
    const ES_AUTOHSCROLL: u32 = 0x0080;
    const LBS_NOTIFY: u32 = 0x0001;
    const LBS_NOINTEGRALHEIGHT: u32 = 0x0100;
    const LBS_DISABLENOSCROLL: u32 = 0x1000;

    const SW_SHOW: i32 = 5;
    const CW_USEDEFAULT: i32 = -2147483648i32;

    const MF_STRING: u32 = 0x0000;
    const MF_POPUP: u32 = 0x0010;
    const MF_SEPARATOR: u32 = 0x0800;
    const MF_RIGHTJUSTIFY: u32 = 0x4000;
    const MF_CHECKED: u32 = 0x0008;
    const LBS_OWNERDRAWFIXED: u32 = 0x0010;
    const LBS_HASSTRINGS: u32 = 0x0040;
    const BS_OWNERDRAW: u32 = 0x000B;

    const MB_ICONERROR: u32 = 0x10;
    const MB_ICONINFORMATION: u32 = 0x40;

    const VK_F3: usize = 0x72;
    const VK_F5: usize = 0x74;
    const VK_RETURN: usize = 0x0D;
    const VK_OEM_PLUS: usize = 0xBB;
    const VK_OEM_MINUS: usize = 0xBD;


    const CMD_OPEN: usize = 1001;
    const CMD_RELOAD: usize = 1002;
    const CMD_EXIT: usize = 1003;
    const CMD_FIND: usize = 1004;
    const CMD_NEXT: usize = 1005;
    const CMD_PREV: usize = 1006;
    const CMD_ZOOM_IN: usize = 1007;
    const CMD_ZOOM_OUT: usize = 1008;
    const CMD_ZOOM_RESET: usize = 1009;
    const CMD_ABOUT: usize = 1010;
    const CMD_BACK: usize = 1011;
    const CMD_FORWARD: usize = 1012;
    const CMD_CSV: usize = 1013;
    const CMD_LANG: usize = 1014;
    const CMD_NAMES: usize = 1015;
    const CMD_SORT_ADDR: usize = 1030;
    const CMD_SORT_READS: usize = 1031;
    const CMD_SORT_WRITES: usize = 1032;
    const CMD_SORT_USES: usize = 1033;
    const CMD_FILTER_ALL: usize = 1040;
    const CMD_FILTER_BIT: usize = 1041;
    const CMD_FILTER_REG: usize = 1042;
    const CMD_FILTER_WORD: usize = 1043;
    const CMD_NOTE_NET: usize = 1050;
    const CMD_NOTE_SIG: usize = 1051;
    const CMD_LIBRARY: usize = 1052;
    const CMD_THEME_TOGGLE: usize = 1060;
    const CMD_THEME_BASE: usize = 1061;
    const CMD_PALETTE_BASE: usize = 1070;
    const ID_DLG_EDIT: i32 = 1;
    const ID_DLG_OK: i32 = 2;
    const ID_DLG_CANCEL: i32 = 3;
    const ID_DLG_CLEAR: i32 = 4;
    const CMD_TAB_MNEM: usize = 1020;
    const CMD_TAB_SIG: usize = 1021;
    const CMD_TAB_SRCH: usize = 1022;

    const ID_EDIT: i32 = 2001;
    const ID_FIND: i32 = 2003;
    const ID_PREV: i32 = 2004;
    const ID_NEXT: i32 = 2005;
    const ID_LIST: i32 = 2002;

    const TOOLBAR_H: i32 = 48;
    const LADDER_HEADER_H: i32 = 36;
    const SEARCH_X: i32 = 62;
    const SEARCH_MAX_W: i32 = 300;
    const LIBRARY_BUTTON_W: i32 = 36;
    const ZOOM_MIN: f64 = 0.4;
    const ZOOM_MAX: f64 = 2.5;
    const ZOOM_STEP: f64 = 0.15;
    const LEFT_W_DEFAULT: i32 = 300;
    const RIGHT_W_DEFAULT: i32 = 360;
    const BOTTOM_H_DEFAULT: i32 = 158;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    impl Rect {
        fn new(l: i32, t: i32, r: i32, b: i32) -> Rect {
            Rect {
                left: l,
                top: t,
                right: r,
                bottom: b,
            }
        }
        fn w(&self) -> i32 {
            (self.right - self.left).max(0)
        }
        fn h(&self) -> i32 {
            (self.bottom - self.top).max(0)
        }
        fn contains(&self, x: i32, y: i32) -> bool {
            x >= self.left && x < self.right && y >= self.top && y < self.bottom
        }
    }

    // Один расчёт геометрии для рисования и обработки клика.
    fn zoom_buttons(area: Rect) -> Option<[(Rect, usize); 3]> {
        const TOTAL: i32 = 144;
        if area.w() < TOTAL + 16 || area.h() < LADDER_HEADER_H {
            return None;
        }
        let x = area.right - 8 - TOTAL;
        let y = area.top + 5;
        Some([
            (Rect::new(x, y, x + 32, y + 26), CMD_ZOOM_OUT),
            (Rect::new(x + 36, y, x + 108, y + 26), CMD_ZOOM_RESET),
            (Rect::new(x + 112, y, x + TOTAL, y + 26), CMD_ZOOM_IN),
        ])
    }

    fn network_button(area: Rect) -> Option<Rect> {
        if area.w() < 200 || area.h() < LADDER_HEADER_H { return None; }
        let right = zoom_buttons(area)?[0].0.left - 4;
        Some(Rect::new(right - 28, area.top + 5, right, area.top + 31))
    }
    fn signal_button(area: Rect) -> Option<Rect> {
        if area.w() < 60 || area.h() < 36 { return None; }
        Some(Rect::new(area.right - 36, area.top + 5, area.right - 8, area.top + 31))
    }
    fn library_button(client: Rect) -> Option<Rect> {
        if client.w() < SEARCH_X + 40 + LIBRARY_BUTTON_W + 24 {
            return None;
        }
        Some(Rect::new(client.right - 8 - LIBRARY_BUTTON_W, 8,
            client.right - 8, TOOLBAR_H - 8))
    }

    fn search_width(client: Rect) -> i32 {
        let end = library_button(client).map(|r| r.left - 12).unwrap_or(client.right - 8);
        (end - SEARCH_X).clamp(0, SEARCH_MAX_W)
    }

    #[cfg(test)]
    mod toolbar_tests {
        use super::*;
        #[test]
        fn library_icon_and_search_do_not_overlap() {
            for width in [162, 250, 400, 1045, 1500] {
                let client = Rect::new(0, 0, width, 600);
                let r = library_button(client).unwrap();
                assert_eq!(r.right, width - 8);
                assert!(r.bottom < TOOLBAR_H);
                assert!(SEARCH_X + search_width(client) <= r.left - 12);
                assert!(r.contains(r.left + 1, r.top + 1));
            }
            let narrow = Rect::new(0, 0, 100, 600);
            assert!(library_button(narrow).is_none());
            assert!(SEARCH_X + search_width(narrow) <= narrow.right);
        }
        #[test]
        fn notes_button_does_not_overlap_zoom() {
            let area=Rect::new(300,48,684,550);
            let note=network_button(area).unwrap();
            assert!(note.right<zoom_buttons(area).unwrap()[0].0.left);
            assert!(note.bottom<=ladder_content(area).top);
            assert!(network_button(Rect::new(0,0,199,300)).is_none());
        }
    }

    fn ladder_content(area: Rect) -> Rect {
        Rect::new(area.left + 6, area.top + LADDER_HEADER_H,
                  area.right - 6, area.bottom - 6)
    }

    fn zoom_value(current: f64, command: usize) -> f64 {
        match command {
            CMD_ZOOM_IN => (current + ZOOM_STEP).clamp(ZOOM_MIN, ZOOM_MAX),
            CMD_ZOOM_OUT => (current - ZOOM_STEP).clamp(ZOOM_MIN, ZOOM_MAX),
            CMD_ZOOM_RESET => 1.0,
            _ => current,
        }
    }

    fn zoom_label(zoom: f64) -> String {
        format!("{}%", (zoom * 100.0).round() as i32)
    }

    fn zoom_hit(area: Rect, x: i32, y: i32) -> Option<usize> {
        zoom_buttons(area)?.iter()
            .find(|(r, _)| r.contains(x, y)).map(|(_, cmd)| *cmd)
    }

    #[cfg(test)]
    mod zoom_tests {
        use super::*;
        #[test]
        fn bounds_and_reset() {
            assert_eq!(zoom_value(2.49, CMD_ZOOM_IN), 2.5);
            assert_eq!(zoom_value(0.41, CMD_ZOOM_OUT), 0.4);
            assert_eq!(zoom_value(2.5, CMD_ZOOM_RESET), 1.0);
            assert_eq!(zoom_label(1.15), "115%");
            assert_eq!(zoom_label(0.4), "40%");
        }
        #[test]
        fn buttons_follow_right_edge_and_do_not_overlap_content() {
            for area in [Rect::new(300, 48, 1010, 630), Rect::new(160, 48, 320, 300), Rect::new(400, 48, 950, 500)] {
                let buttons = zoom_buttons(area).unwrap();
                assert_eq!(buttons[2].0.right, area.right - 8);
                for (rect, cmd) in buttons {
                    assert!(rect.left >= area.left && rect.bottom <= ladder_content(area).top);
                    assert_eq!(zoom_hit(area, rect.left + 1, rect.top + 1), Some(cmd));
                }
                assert_eq!(zoom_hit(area, area.right - 1, area.top + 8), None);
            }
            assert!(zoom_buttons(Rect::new(0, 0, 159, 100)).is_none());
            assert!(zoom_buttons(Rect::new(0, 0, 400, 35)).is_none());
        }
    }

    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        w_param: usize,
        l_param: isize,
        time: u32,
        pt: Point,
        l_private: u32,
    }

    #[repr(C)]
    struct WndClassW {
        style: u32,
        lpfn_wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize>,
        cb_cls_extra: i32,
        cb_wnd_extra: i32,
        h_instance: *mut c_void,
        h_icon: *mut c_void,
        h_cursor: *mut c_void,
        hbr_background: *mut c_void,
        lpsz_menu_name: *const u16,
        lpsz_class_name: *const u16,
    }

    #[repr(C)]
    struct WndClassExW {
        cb_size: u32,
        style: u32,
        wnd_proc: Option<unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize>,
        cls_extra: i32,
        wnd_extra: i32,
        instance: *mut c_void,
        icon: *mut c_void,
        cursor: *mut c_void,
        background: *mut c_void,
        menu_name: *const u16,
        class_name: *const u16,
        icon_small: *mut c_void,
    }

    #[repr(C)]
    struct PaintStruct {
        hdc: Hdc,
        f_erase: i32,
        rc_paint: Rect,
        f_restore: i32,
        f_inc_update: i32,
        reserved: [u8; 32],
    }

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: Hwnd,
        h_instance: *mut c_void,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: *mut c_void,
        lpstr_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassExW(class: *const WndClassExW) -> u16;
        fn RegisterClassW(class: *const WndClassW) -> u16;
        fn CreateWindowExW(
            ex_style: u32,
            class_name: *const u16,
            title: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: Hwnd,
            menu: *mut c_void,
            instance: *mut c_void,
            param: *mut c_void,
        ) -> Hwnd;
        fn DefWindowProcW(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize;
        fn GetMessageW(msg: *mut Msg, hwnd: Hwnd, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostQuitMessage(code: i32);
        fn PostMessageW(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> i32;
        fn ValidateRect(hwnd: Hwnd, rect: *const Rect) -> i32;
        fn DestroyAcceleratorTable(table: *mut c_void) -> i32;
        fn ShowWindow(hwnd: Hwnd, cmd: i32) -> i32;
        fn UpdateWindow(hwnd: Hwnd) -> i32;
        fn GetClientRect(hwnd: Hwnd, rect: *mut Rect) -> i32;
        fn SetWindowTextW(hwnd: Hwnd, text: *const u16) -> i32;
        fn GetWindowTextW(hwnd: Hwnd, text: *mut u16, max: i32) -> i32;
        fn GetWindowTextLengthW(hwnd: Hwnd) -> i32;
        fn TrackPopupMenu(menu: Hmenu, flags: u32, x: i32, y: i32, reserved: i32, hwnd: Hwnd, rect: *const Rect) -> u32;
        fn OpenClipboard(hwnd: Hwnd) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn SetClipboardData(format: u32, memory: *mut c_void) -> *mut c_void;
        fn GetDC(hwnd: Hwnd) -> Hdc;
        fn ReleaseDC(hwnd: Hwnd, hdc: Hdc) -> i32;
        fn LoadCursorW(instance: *mut c_void, name: *const u16) -> *mut c_void;
        fn CreateMenu() -> Hmenu;
        fn CreatePopupMenu() -> Hmenu;
        fn AppendMenuW(menu: Hmenu, flags: u32, id: usize, text: *const u16) -> i32;
        fn SetMenu(hwnd: Hwnd, menu: Hmenu) -> i32;
        fn GetMenu(hwnd: Hwnd) -> Hmenu;
        fn DestroyMenu(menu: Hmenu) -> i32;
        fn DrawMenuBar(hwnd: Hwnd) -> i32;
        fn RedrawWindow(hwnd:Hwnd,rect:*const Rect,region:*mut c_void,flags:u32)->i32;
        fn DrawFocusRect(hdc:Hdc,rect:*const Rect)->i32;
        fn TrackMouseEvent(event:*mut TrackMouse)->i32;
        fn SetWindowLongPtrW(hwnd: Hwnd, index: i32, value: isize) -> isize;
        fn GetWindowLongPtrW(hwnd: Hwnd, index: i32) -> isize;
        fn MessageBoxW(hwnd: Hwnd, text: *const u16, caption: *const u16, flags: u32) -> i32;
        fn SendMessageW(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize;
        fn BeginPaint(hwnd: Hwnd, ps: *mut PaintStruct) -> Hdc;
        fn EndPaint(hwnd: Hwnd, ps: *const PaintStruct) -> i32;
        fn InvalidateRect(hwnd: Hwnd, rect: *const Rect, erase: i32) -> i32;
        fn FillRect(hdc: Hdc, rect: *const Rect, brush: Hbrush) -> i32;
        fn FrameRect(hdc: Hdc, rect: *const Rect, brush: Hbrush) -> i32;
        fn SetFocus(hwnd: Hwnd) -> Hwnd;
        fn IsWindow(hwnd: Hwnd) -> i32;
        fn EnableWindow(hwnd: Hwnd, enable: i32) -> i32;
        fn DestroyWindow(hwnd: Hwnd) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
        fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
        fn GlobalLock(memory: *mut c_void) -> *mut c_void;
        fn GlobalUnlock(memory: *mut c_void) -> i32;
        fn GlobalFree(memory: *mut c_void) -> *mut c_void;
        fn SetLastError(code: u32);
    }

    #[link(name="dwmapi")]
    extern "system" {fn DwmSetWindowAttribute(hwnd:Hwnd,attr:u32,value:*const c_void,size:u32)->i32;}
    #[link(name="advapi32")]
    extern "system" {
        fn RegGetValueW(key:*mut c_void,subkey:*const u16,value:*const u16,flags:u32,ty:*mut u32,data:*mut c_void,size:*mut u32)->i32;
    }

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateFontW(
            height: i32,
            width: i32,
            escapement: i32,
            orientation: i32,
            weight: i32,
            italic: u32,
            underline: u32,
            strike_out: u32,
            charset: u32,
            out_precision: u32,
            clip_precision: u32,
            quality: u32,
            pitch_and_family: u32,
            face: *const u16,
        ) -> Hfont;
        fn SelectObject(hdc: Hdc, object: *mut c_void) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn CreateSolidBrush(color: u32) -> Hbrush;
        fn CreatePen(style: i32, width: i32, color: u32) -> Hpen;
        fn SetTextColor(hdc: Hdc, color: u32) -> u32;
        fn SetBkMode(hdc: Hdc, mode: i32) -> i32;
        fn SetBkColor(hdc:Hdc,color:u32)->u32;
        fn TextOutW(hdc: Hdc, x: i32, y: i32, text: *const u16, len: i32) -> i32;
        fn GetTextExtentPoint32W(hdc: Hdc, text: *const u16, len: i32, size: *mut Size) -> i32;
        fn MoveToEx(hdc: Hdc, x: i32, y: i32, old: *mut Point) -> i32;
        fn LineTo(hdc: Hdc, x: i32, y: i32) -> i32;
        fn RoundRect(hdc: Hdc, l: i32, t: i32, r: i32, b: i32, ew: i32, eh: i32) -> i32;
        fn GetStockObject(index: i32) -> *mut c_void;
        fn SaveDC(hdc: Hdc) -> i32;
        fn RestoreDC(hdc: Hdc, saved: i32) -> i32;
        fn IntersectClipRect(hdc: Hdc, l: i32, t: i32, r: i32, b: i32) -> i32;
    }

    #[repr(C)]
    struct DrawItem {
        ctl_type:u32, ctl_id:u32, item_id:u32, item_action:u32, item_state:u32,
        hwnd_item:Hwnd, hdc:Hdc, rect:Rect, item_data:usize,
    }
    #[repr(C)]
    struct MeasureItem {ctl_type:u32,ctl_id:u32,item_id:u32,item_width:u32,item_height:u32,item_data:usize}
    #[repr(C)]
    struct TrackMouse {size:u32,flags:u32,hwnd:Hwnd,hover_time:u32}

    #[repr(C)]
    struct Size {
        cx: i32,
        cy: i32,
    }

    const WM_VSCROLL: u32 = 0x0115;
    const DEFAULT_CHARSET: u32 = 1;
    const FW_NORMAL: i32 = 400;
    const FW_BOLD: i32 = 700;
    const TRANSPARENT: i32 = 1;
    const GWLP_USERDATA: i32 = -21;

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    // All UI state belongs to the GUI thread. No mutable global raw pointers.
    thread_local! {
        static SETTINGS:Cell<Settings>=const{Cell::new(Settings::DEFAULT)};
        static COLORS:Cell<Colors>=const{Cell::new(Colors::new(false,Palette::Blue))};
        static BRUSHES:RefCell<std::collections::BTreeMap<u32,GdiOwned>>=RefCell::new(std::collections::BTreeMap::new());
        static MAIN_WINDOW:Cell<Hwnd>=const{Cell::new(null_mut())};
        static HOVER:Cell<Option<(i32,i32)>>=const{Cell::new(None)};
    }
    fn colors()->Colors{COLORS.with(Cell::get)}
    fn settings()->Settings{SETTINGS.with(Cell::get)}
    fn appearance_path()->Option<PathBuf>{
        std::env::var_os("LOCALAPPDATA").filter(|s|!s.is_empty()).map(|p|PathBuf::from(p).join("cioprg-ladder").join("appearance.conf"))
    }
    unsafe fn system_dark()->bool{
        let mut value=1u32;let mut len=4u32;
        let status=RegGetValueW((-2147483647i32 as isize) as *mut c_void,
            wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(),
            wide("AppsUseLightTheme").as_ptr(),0x10,null_mut(),(&mut value as *mut u32).cast(),&mut len);
        status==0&&len==4&&value==0
    }
    unsafe fn resolve(s:Settings){
        SETTINGS.with(|v|v.set(s));
        COLORS.with(|v|v.set(Colors::new(s.mode.dark(if s.mode==Mode::System{system_dark()}else{false}),s.palette)));
    }
    unsafe fn initialize_appearance(){
        if let Some(path)=appearance_path(){
            match Settings::load(&path){
                Ok(s)=>resolve(s),
                Err(e)=>message(null_mut(),&format!("Настройки оформления не прочитаны. Используется Classic Light.\n{e}"),true),
            }
        }
    }
    unsafe fn brush(color:u32)->Hbrush{
        // Brushes are cached by colour, not deleted during WM_CTLCOLOR.
        BRUSHES.with(|cache|{
            let mut cache=cache.borrow_mut();
            cache.entry(color).or_insert_with(||GdiOwned(CreateSolidBrush(color))).0
        })
    }
    unsafe fn refresh_appearance(hwnd:Hwnd){
        if hwnd.is_null()||IsWindow(hwnd)==0{return;}
        let dark=colors().dark as i32;
        // Supported DWM attribute; unsupported systems retain native caption.
        let _=DwmSetWindowAttribute(hwnd,20,(&dark as *const i32).cast(),4);
        RedrawWindow(hwnd,null(),null_mut(),0x0001|0x0004|0x0080|0x0400);
    }
    unsafe fn refresh_all(origin:Hwnd,rebuild:bool){
        let main=MAIN_WINDOW.with(Cell::get);
        let lib=LIB_WINDOW.with(Cell::get);
        for window in [main,lib]{
            if window.is_null()||IsWindow(window)==0{continue;}
            if rebuild{
                if window==main{rebuild_menu(window);}else{rebuild_library_menu(window);}
            }
            refresh_appearance(window);
        }
        if origin!=main&&origin!=lib{refresh_appearance(origin);}
    }
    unsafe fn appearance_command(hwnd:Hwnd,id:usize)->bool{
        let mut next=settings();
        if id==CMD_THEME_TOGGLE{
            next.mode=if colors().dark{Mode::Light}else{Mode::Dark};
        }else if let Some(mode)=id.checked_sub(CMD_THEME_BASE).and_then(|i|Mode::ALL.get(i)){
            next.mode=*mode;
        }else if let Some(palette)=id.checked_sub(CMD_PALETTE_BASE).and_then(|i|Palette::ALL.get(i)){
            next.palette=*palette;
        }else{return false;}
        resolve(next);
        refresh_all(hwnd,true);
        let result=appearance_path().ok_or_else(||std::io::Error::new(std::io::ErrorKind::NotFound,"LOCALAPPDATA отсутствует")).and_then(|p|next.save(&p));
        if let Err(e)=result{message(hwnd,&format!("Оформление изменено, но настройки не сохранены:\n{e}"),true);}
        true
    }
    unsafe fn append_appearance_menu(bar:Hmenu){
        let s=settings();
        let palette=CreatePopupMenu();
        for (i,p) in Palette::ALL.into_iter().enumerate(){
            AppendMenuW(palette,MF_STRING|if p==s.palette{MF_CHECKED}else{0},CMD_PALETTE_BASE+i,wide(p.name()).as_ptr());
        }
        AppendMenuW(bar,MF_POPUP|MF_RIGHTJUSTIFY,palette as usize,wide(&format!("Палитра: {}",s.palette.name())).as_ptr());
        let modes=CreatePopupMenu();
        for (i,m) in Mode::ALL.into_iter().enumerate(){
            let label=match m{Mode::Light=>"Светлая",Mode::Dark=>"Тёмная",Mode::System=>"Как в Windows"};
            AppendMenuW(modes,MF_STRING|if m==s.mode{MF_CHECKED}else{0},CMD_THEME_BASE+i,wide(label).as_ptr());
        }
        AppendMenuW(bar,MF_POPUP,modes as usize,wide("Тема").as_ptr());
        AppendMenuW(bar,MF_STRING,CMD_THEME_TOGGLE,wide(if colors().dark{"☀"}else{"☾"}).as_ptr());
    }
    unsafe fn rebuild_library_menu(hwnd:Hwnd){
        let bar=CreateMenu();
        append_appearance_menu(bar);
        let old=GetMenu(hwnd);
        if SetMenu(hwnd,bar)!=0{
            if !old.is_null(){DestroyMenu(old);}
            DrawMenuBar(hwnd);
        }else{DestroyMenu(bar);}
    }
    unsafe fn appearance_message(hwnd:Hwnd,msg:u32,wparam:usize,lparam:isize)->Option<isize>{
        // These callbacks must not borrow App: native controls send them synchronously.
        match msg{
            WM_SETTINGCHANGE=>{
                if settings().mode==Mode::System{
                    let old=colors();
                    resolve(settings());
                    if old!=colors(){refresh_all(hwnd,true);}
                }
                None
            }
            WM_ERASEBKGND=>{
                let mut r=Rect::default();GetClientRect(hwnd,&mut r);
                FillRect(wparam as Hdc,&r,brush(colors().bg));
                Some(1)
            }
            0x0133|0x0134|0x0135|0x0136|0x0138=>{
                let hdc=wparam as Hdc;let c=colors();
                SetTextColor(hdc,c.text);SetBkColor(hdc,c.panel);SetBkMode(hdc,2);
                Some(brush(c.panel) as isize)
            }
            WM_MEASUREITEM if lparam!=0=>{
                let m=&mut *(lparam as *mut MeasureItem);
                if m.ctl_type==2&&(m.ctl_id==ID_LIST as u32||m.ctl_id==3003){
                    m.item_height=18;Some(1)
                }else{None}
            }
            WM_DRAWITEM if lparam!=0=>{
                let d=&*(lparam as *const DrawItem);
                if d.ctl_type==2||d.ctl_type==4{draw_native_item(d);Some(1)}else{None}
            }
            _=>None,
        }
    }
    unsafe fn draw_native_item(d:&DrawItem){
        let c=colors();
        let selected=d.item_state&1!=0;
        let disabled=d.item_state&4!=0;
        let saved=SaveDC(d.hdc);
        if saved==0{return;}
        IntersectClipRect(d.hdc,d.rect.left,d.rect.top,d.rect.right,d.rect.bottom);
        {
            let g=Gfx::new(d.hdc,1.0);
            if d.ctl_type==2{
                g.fill(d.rect,if selected{c.selection}else{c.panel});
                if selected{g.fill(Rect::new(d.rect.left,d.rect.top,d.rect.left+3,d.rect.bottom),c.accent);}
                if d.item_id!=u32::MAX{
                    let len=SendMessageW(d.hwnd_item,0x018A,d.item_id as usize,0); // LB_GETTEXTLEN
                    if len>=0{
                        let mut text=vec![0u16;len as usize+1];
                        let n=SendMessageW(d.hwnd_item,0x0189,d.item_id as usize,text.as_mut_ptr() as isize); // LB_GETTEXT
                        if n>=0&&n<=len{g.text(d.rect.left+7,d.rect.top+2,&String::from_utf16_lossy(&text[..n as usize]),if disabled{c.dim}else{c.text},false);}
                    }
                }
            }else{
                g.fill(d.rect,c.bg);
                g.round_rect(d.rect,if selected{c.pressed}else{c.panel},c.line,5);
                let mut text=vec![0u16;GetWindowTextLengthW(d.hwnd_item).max(0) as usize+1];
                let n=GetWindowTextW(d.hwnd_item,text.as_mut_ptr(),text.len() as i32).max(0) as usize;
                let text=String::from_utf16_lossy(&text[..n]);
                g.text_center((d.rect.left+d.rect.right)/2,d.rect.top+(d.rect.h()-12).max(0)/2,&text,if disabled{c.dim}else{c.text});
            }
            if d.item_state&0x10!=0{
                let r=Rect::new(d.rect.left+3,d.rect.top+2,d.rect.right-2,d.rect.bottom-2);
                DrawFocusRect(d.hdc,&r);
            }
        }
        RestoreDC(d.hdc,saved);
    }
    fn button_fill(rect:Rect,disabled:bool,active:bool)->u32{
        let c=colors();
        if disabled{return c.panel;}
        if HOVER.with(Cell::get).is_some_and(|(x,y)|rect.contains(x,y)){c.hover}
        else if active{c.selection}else{c.panel}
    }

    // ----------------------------------------------------------------- app

    struct RungEntry {
        section: usize,
        index: usize,
    }

    struct App {
        hwnd: Hwnd,
        edit: Hwnd,
        list: Hwnd,
        program: Option<Program>,
        index: Option<Index>,
        entries: Vec<RungEntry>,
        list_map: Vec<Option<usize>>,
        sel: usize,          // индекс в entries
        sel_prim: Option<usize>,
        sel_param: Option<usize>,
        zoom: f64,
        left_w: i32,
        right_w: i32,
        bottom_h: i32,
        drag: Option<u8>,
        pan_x: i32,
        pan_y: i32,
        panning: bool,
        drag_point: (i32, i32),
        info_scroll: i32,
        scroll: i32,         // прокрутка области схемы, если не влезает
        hits: Vec<Hit>,
        hit_pos: Option<usize>,
        source_line: Option<usize>,
        query: String,
        file: Option<PathBuf>,
        names: Names,
        notes: Notes,
        notes_path: PathBuf,
        notes_read_error: bool,
        list_items: Vec<(String, Option<usize>)>,
        lang: Lang,
        tab: Tab,
        hist: Vec<usize>,
        hist_pos: usize,
        sig_scroll: i32,
        mn_scroll: i32,
        hits_scroll: i32,
        sort: SortMode,
        filter: KindFilter,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Tab {
        Mnemonics,
        Signals,
        Search,
        Messages,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum SortMode {
        Address,
        Reads,
        Writes,
        Uses,
    }

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum KindFilter {
        All,
        Bit,
        Register,
        Word,
    }

    // Владелец — окно (одна сильная ссылка в GWLP_USERDATA).
    // Каждый callback держит собственную Rc; WM_NCDESTROY может случиться
    // внутри синхронного Win32-вызова, не уничтожая активный callback.
    struct WindowState<T> {
        data: RefCell<T>,
        quit_on_destroy: bool,
        resize: Cell<bool>,
        repaint: Cell<bool>,
        close: Cell<bool>,
    }

    impl<T> WindowState<T> {
        fn new(data: T, quit_on_destroy: bool) -> Rc<Self> {
            Rc::new(Self { data: RefCell::new(data), quit_on_destroy,
                resize: Cell::new(false), repaint: Cell::new(false), close: Cell::new(false) })
        }
        unsafe fn flush(&self, hwnd: Hwnd) {
            if IsWindow(hwnd) == 0 { return; }
            if self.close.replace(false) {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                return;
            }
            if self.resize.replace(false) {
                PostMessageW(hwnd, WM_SIZE, 0, 0);
            }
            if self.repaint.replace(false) {
                InvalidateRect(hwnd, null(), 1);
            }
        }
    }

    unsafe fn detach<T>(hwnd: Hwnd) {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState<T>;
        if !ptr.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            drop(Rc::from_raw(ptr));
        }
    }

    unsafe fn dispatch<T>(
        hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize,
        handler: unsafe fn(Hwnd, u32, usize, isize, &mut T) -> isize,
    ) -> isize {
        if msg == WM_NCCREATE {
            if lparam == 0 { return 0; }
            // lpCreateParams — первый член CREATESTRUCTW.
            let ptr = *(lparam as *const *const WindowState<T>);
            if ptr.is_null() { return 0; }
            Rc::increment_strong_count(ptr);
            SetLastError(0);
            let old = SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
            if old == 0 && GetLastError() != 0 {
                drop(Rc::from_raw(ptr));
                return 0;
            }
            let result = DefWindowProcW(hwnd, msg, wparam, lparam);
            if result == 0 { detach::<T>(hwnd); }
            return result;
        }
        if msg == WM_NCDESTROY {
            detach::<T>(hwnd);
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowState<T>;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        Rc::increment_strong_count(ptr);
        let slot = Rc::from_raw(ptr);
        if msg == WM_DESTROY {
            if slot.quit_on_destroy { PostQuitMessage(0); }
            return 0;
        }
        let result = match slot.data.try_borrow_mut() {
            Ok(mut state) => handler(hwnd, msg, wparam, lparam, &mut *state),
            Err(_) => {
                // Синхронные уведомления от собственных контролов не должны
                // снова запускать команду. Изменение размеров, paint и close
                // коалесцируются до окончания внешней обработки.
                match msg {
                    WM_PAINT => { slot.repaint.set(true); ValidateRect(hwnd, null()); 0 }
                    WM_SIZE => { slot.resize.set(true); 0 }
                    WM_CLOSE => { slot.close.set(true); 0 }
                    WM_COMMAND | WM_KEYDOWN | WM_MOUSEMOVE | WM_MOUSEWHEEL
                    | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MBUTTONDOWN | WM_MBUTTONUP => 0,
                    _ => DefWindowProcW(hwnd, msg, wparam, lparam),
                }
            }
        };
        // При вложенном callback внешнее заимствование ещё активно.
        if slot.data.try_borrow().is_ok() { slot.flush(hwnd); }
        result
    }

    #[cfg(test)]
    mod state_tests {
        use super::*;
        // Реальное скрытое окно Win32, без UI-автоматизации и таймеров.
        // Проверяем WM_NCCREATE / повторный SendMessage / WM_NCDESTROY.
        unsafe fn test_message(hwnd: Hwnd, msg: u32, w: usize, l: isize, count: &mut u32) -> isize {
            match msg {
                WM_CREATE => {
                    SendMessageW(hwnd, WM_COMMAND, 1, 0);
                    0
                }
                WM_COMMAND => {
                    *count += 1;
                    if w == 1 {
                        SendMessageW(hwnd, WM_COMMAND, 2, 0);
                    }
                    0
                }
                _ => DefWindowProcW(hwnd, msg, w, l),
            }
        }
        unsafe extern "system" fn test_proc(hwnd: Hwnd, msg: u32, w: usize, l: isize) -> isize {
            dispatch(hwnd, msg, w, l, test_message)
        }
        #[test]
        fn native_window_lifetime_and_reentrant_send_message() {
            unsafe {
                let instance = GetModuleHandleW(null());
                let class = wide("CioprgDispatchLifetimeTest");
                let wc = WndClassW {
                    style: 0, lpfn_wnd_proc: Some(test_proc),
                    cb_cls_extra: 0, cb_wnd_extra: 0, h_instance: instance,
                    h_icon: null_mut(), h_cursor: null_mut(), hbr_background: null_mut(),
                    lpsz_menu_name: null(), lpsz_class_name: class.as_ptr(),
                };
                assert_ne!(RegisterClassW(&wc), 0);
                let slot = WindowState::new(0u32, false);
                let hwnd = CreateWindowExW(0, class.as_ptr(), wide("test").as_ptr(),
                    WS_OVERLAPPEDWINDOW, 0, 0, 200, 200, null_mut(), null_mut(),
                    instance, Rc::as_ptr(&slot) as *mut c_void);
                assert!(!hwnd.is_null(), "CreateWindowExW: {}", GetLastError());
                assert_eq!(Rc::strong_count(&slot), 2);
                assert_eq!(*slot.data.borrow(), 0);
                SendMessageW(hwnd, WM_COMMAND, 1, 0);
                let count = *slot.data.borrow();
                SendMessageW(hwnd, WM_CLOSE, 0, 0);
                assert_eq!(IsWindow(hwnd), 0);
                assert_eq!(Rc::strong_count(&slot), 1);
                assert_eq!(count, 1, "вложенная команда не должна повторно менять состояние");
            }
        }

        #[test]
        fn nested_mutation_is_rejected_and_owner_survives() {
            let slot = WindowState::new(42, false);
            let window = Rc::clone(&slot);
            let mut data = slot.data.borrow_mut();
            assert!(window.data.try_borrow_mut().is_err());
            window.repaint.set(true);
            *data += 1;
            drop(data);
            drop(window);
            assert_eq!(*slot.data.borrow(), 43);
            assert!(slot.repaint.get());
        }
    }

    impl App {
        fn current(&self) -> Option<(usize, usize)> {
            self.entries.get(self.sel).map(|e| (e.section, e.index))
        }

        fn rung(&self) -> Option<&cioprg_ladder::model::Rung> {
            let (s, i) = self.current()?;
            let prog = self.program.as_ref()?;
            prog.sections
                .get(s)?
                .rungs
                .iter()
                .find(|r| r.index == i)
        }
    }

    fn rung_summary(r: &cioprg_ladder::model::Rung) -> String {
        match &r.out {
            Out::Coil { bit, negated, .. } => format!(
                "{}{}",
                if *negated { "/" } else { "" },
                bit.label()
            ),
            Out::Func { args, .. } => {
                let last = args.last().cloned().unwrap_or_default();
                if last.starts_with('#') || last.starts_with('M') {
                    last
                } else {
                    args.first().cloned().unwrap_or_default()
                }
            }
        }
    }

    fn load_file(app: &mut App, path: &Path) {
        let program = match cioprg_ladder::load(path) {
            Ok(p) => p,
            Err(e) => {
                message(app.hwnd, &format!("Не удалось прочитать файл (требуется UTF-8):\n{}\n{}", path.display(), e), true);
                return;
            }
        };
        let index = Index::build(&program);

        let mut entries = Vec::new();
        let mut items: Vec<(String, Option<usize>)> = Vec::new();
        let mut list_map: Vec<Option<usize>> = Vec::new();
        for (section, sec) in program.sections.iter().enumerate() {
            if sec.rungs.is_empty() {
                continue;
            }
            items.push((format!("──────  {}  ──────", sec.title), None));
            list_map.push(None);
            for rung in &sec.rungs {
                entries.push(RungEntry {
                    section,
                    index: rung.index,
                });
                items.push((
                    format!(
                        "{:>4}  {:<6} {}",
                        rung.index,
                        rung.out.op(),
                        rung_summary(rung)
                    ),
                    Some(entries.len() - 1),
                ));
                list_map.push(Some(entries.len() - 1));
            }
        }

        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let title = format!(
            "cioprg-ladder {} — {} · {} строк · {} инструкций{}",
            APP_VERSION,
            name,
            program.rung_count(),
            program.instr_count(),
            if program.warnings.is_empty() && index.warnings.is_empty() { "" } else { " · НЕПОЛНЫЙ / НЕПРОВЕРЕННЫЙ АНАЛИЗ" }
        );
        unsafe {
            let t = wide(&title);
            SetWindowTextW(app.hwnd, t.as_ptr());
        }

        let diagnostics: Vec<String> = program.warnings.iter().chain(index.warnings.iter()).cloned().collect();
        app.hist.clear();
        app.hist_pos = 0;
        app.program = Some(program);
        app.index = Some(index);
        app.entries = entries;
        app.list_map = list_map;
        app.list_items = items;
        app.notes_path = Notes::path_for(path);
        app.notes_read_error = false;
        app.notes = match Notes::load(&app.notes_path) {
            Ok(n) => n,
            Err(e) => {
                app.notes_read_error = true;
                message(app.hwnd, &format!("Не удалось прочитать комментарии. Запись отключена до повторной загрузки:\n{e}"), true);
                Notes::default()
            }
        };
        let bound = app.entries.iter().filter(|e| bound_note(app,e.section,e.index).is_some()).count();
        let unbound = app.notes.network_count().saturating_sub(bound);
        if unbound != 0 {
            message(app.hwnd,&format!("{unbound} комментариев требуют проверки привязки. [?] — неподтверждённый комментарий. Автоматический перенос исключён."),false);
        }

        // Автоподгрузка справочников из папки CIO:
        // IONAME.DAT (входы/выходы) + IOMNAME.DAT (регистры) + <имя>.nam
        let mut names = Names::default();
        if let Some(dir) = path.parent() {
            for (file, prio) in [("IONAME.DAT", 1u8), ("IOMNAME.DAT", 2u8)] {
                let candidate = dir.join(file);
                if candidate.is_file() {
                    if let Ok(loaded) = Names::load_with(&candidate, prio) {
                        names.merge(&loaded);
                    }
                }
            }
            let nam = path.with_extension("nam");
            if nam.is_file() {
                if let Ok(loaded) = Names::load_with(&nam, 3) {
                    names.merge(&loaded);
                }
            }
        }
        app.names = names;
        unsafe { refresh_list(app) };
        app.sel = 0;
        app.sel_prim = None;
        app.sel_param = None;
        app.hits.clear();
        app.hit_pos = None;
        app.source_line = None;
        app.hits_scroll = 0;
        app.mn_scroll = 0;
        app.file = Some(path.to_path_buf());
        app.scroll = 0;

        if !app.entries.is_empty() {
            unsafe {
                SendMessageW(app.list, 0x0186, 0, 0); // LB_SETCURSEL
            }
        }
        unsafe {
            InvalidateRect(app.hwnd, null(), 1);
        }
        if !diagnostics.is_empty() {
            message(app.hwnd, &format!("Результат не подтверждён. Замечаний: {}\n{}", diagnostics.len(), diagnostics.iter().take(20).cloned().collect::<Vec<_>>().join("\n")), true);
        }
    }

    fn message(hwnd: Hwnd, text: &str, error: bool) {
        let msg = wide(text);
        let caption = wide("cioprg-ladder");
        unsafe {
            MessageBoxW(
                hwnd,
                msg.as_ptr(),
                caption.as_ptr(),
                if error { MB_ICONERROR } else { MB_ICONINFORMATION },
            );
        }
    }

    fn pick_file(hwnd: Hwnd) -> Option<PathBuf> {
        let filter: Vec<u16> = "Лестничные программы (*.lst)\0*.lst\0Все файлы (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
        let title = wide("Выберите CIOPRG.LST (лестничная программа YASKAWA)");
        let mut buffer = [0u16; 2048];
        let mut ofn = OpenFileNameW {
            l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
            hwnd_owner: hwnd,
            h_instance: null_mut(),
            lpstr_filter: filter.as_ptr(),
            lpstr_custom_filter: null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: buffer.as_mut_ptr(),
            n_max_file: buffer.len() as u32,
            lpstr_file_title: null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: null(),
            lpstr_title: title.as_ptr(),
            flags: 0x0000_1000 | 0x0000_0800 | 0x0008_0000 | 0x0000_0008,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: null(),
            l_cust_data: 0,
            lpfn_hook: null_mut(),
            lpstr_template_name: null(),
            pv_reserved: null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };
        let ok = unsafe { GetOpenFileNameW(&mut ofn) };
        if ok == 0 {
            return None;
        }
        let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
        let path = String::from_utf16_lossy(&buffer[..end]);
        if path.is_empty() {
            None
        } else {
            Some(PathBuf::from(path))
        }
    }

    // ------------------------------------------------------------- menu

    unsafe fn rebuild_menu(hwnd: Hwnd) {
        let bar = CreateMenu();
        let file = CreatePopupMenu();
        AppendMenuW(file, MF_STRING, CMD_OPEN, wide("Открыть…\tCtrl+O").as_ptr());
        AppendMenuW(file, MF_STRING, CMD_RELOAD, wide("Перечитать\tF5").as_ptr());
        AppendMenuW(file, MF_STRING, CMD_NAMES, wide("Загрузить имена сигналов…").as_ptr());
        AppendMenuW(file, MF_STRING, CMD_CSV, wide("Экспорт сигналов в CSV").as_ptr());
        AppendMenuW(file, MF_SEPARATOR, 0, null());
        AppendMenuW(file, MF_STRING, CMD_EXIT, wide("Выход").as_ptr());
        AppendMenuW(bar, MF_POPUP, file as usize, wide("Файл").as_ptr());

        let edit = CreatePopupMenu();
        AppendMenuW(edit, MF_STRING, CMD_FIND, wide("Найти\tCtrl+F").as_ptr());
        AppendMenuW(edit, MF_STRING, CMD_NEXT, wide("Следующее\tF3").as_ptr());
        AppendMenuW(edit, MF_STRING, CMD_PREV, wide("Предыдущее\tShift+F3").as_ptr());
        AppendMenuW(edit, MF_SEPARATOR, 0, null());
        AppendMenuW(edit, MF_STRING, CMD_NOTE_NET, wide("Комментарий к строке…\tCtrl+M").as_ptr());
        AppendMenuW(edit, MF_STRING, CMD_NOTE_SIG, wide("Комментарий к сигналу…\tCtrl+Shift+M").as_ptr());
        AppendMenuW(edit, MF_SEPARATOR, 0, null());
        AppendMenuW(edit, MF_STRING, CMD_BACK, wide("Назад по истории\tAlt+Left").as_ptr());
        AppendMenuW(edit, MF_STRING, CMD_FORWARD, wide("Вперёд по истории\tAlt+Right").as_ptr());
        AppendMenuW(bar, MF_POPUP, edit as usize, wide("Поиск").as_ptr());

        let view = CreatePopupMenu();
        AppendMenuW(view, MF_STRING, CMD_ZOOM_IN, wide("Крупнее\tCtrl++").as_ptr());
        AppendMenuW(view, MF_STRING, CMD_ZOOM_OUT, wide("Мельче\tCtrl+-").as_ptr());
        AppendMenuW(view, MF_STRING, CMD_ZOOM_RESET, wide("Масштаб 100%").as_ptr());
        AppendMenuW(view, MF_SEPARATOR, 0, null());
        AppendMenuW(view, MF_STRING, CMD_TAB_MNEM, wide("Вкладка: мнемоники\tF7").as_ptr());
        AppendMenuW(view, MF_STRING, CMD_TAB_SIG, wide("Вкладка: сигналы\tF8").as_ptr());
        AppendMenuW(view, MF_STRING, CMD_TAB_SRCH, wide("Вкладка: поиск\tF9").as_ptr());
        AppendMenuW(view, MF_SEPARATOR, 0, null());
        AppendMenuW(view, MF_STRING, CMD_SORT_ADDR, wide("Таблица: по адресу").as_ptr());
        AppendMenuW(view, MF_STRING, CMD_SORT_READS, wide("Таблица: по чтениям").as_ptr());
        AppendMenuW(view, MF_STRING, CMD_SORT_WRITES, wide("Таблица: по записям").as_ptr());
        AppendMenuW(view, MF_STRING, CMD_SORT_USES, wide("Таблица: по использованиям").as_ptr());
        AppendMenuW(view, MF_SEPARATOR, 0, null());
        AppendMenuW(view, MF_STRING, CMD_FILTER_ALL, wide("Фильтр: все сигналы").as_ptr());
        AppendMenuW(view, MF_STRING, CMD_FILTER_BIT, wide("Фильтр: биты").as_ptr());
        AppendMenuW(view, MF_STRING, CMD_FILTER_REG, wide("Фильтр: регистры").as_ptr());
        AppendMenuW(view, MF_STRING, CMD_FILTER_WORD, wide("Фильтр: слова").as_ptr());
        AppendMenuW(bar, MF_POPUP, view as usize, wide("Вид").as_ptr());

        let help = CreatePopupMenu();
        AppendMenuW(help, MF_STRING, CMD_LIBRARY, wide("Библиотека инструкций\tF1").as_ptr());
        AppendMenuW(help, MF_STRING, CMD_LANG, wide("Справка: русский / English").as_ptr());
        AppendMenuW(help, MF_STRING, CMD_ABOUT, wide("О программе").as_ptr());
        AppendMenuW(bar, MF_POPUP, help as usize, wide("Справка").as_ptr());

        append_appearance_menu(bar);
        let old = GetMenu(hwnd);
        if SetMenu(hwnd, bar) != 0 {
            DrawMenuBar(hwnd);
            if !old.is_null() { DestroyMenu(old); }
        } else { DestroyMenu(bar); }
    }

    // ----------------------------------------------------------- drawing

    struct PaintSession { hwnd: Hwnd, ps: PaintStruct, hdc: Hdc }
    impl PaintSession {
        unsafe fn begin(hwnd: Hwnd) -> Option<Self> {
            let mut ps: PaintStruct = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if hdc.is_null() { None } else { Some(Self { hwnd, ps, hdc }) }
        }
    }
    impl Drop for PaintSession {
        fn drop(&mut self) { unsafe { EndPaint(self.hwnd, &self.ps); } }
    }

    struct GdiOwned(*mut c_void);
    impl Drop for GdiOwned {
        fn drop(&mut self) { if !self.0.is_null() { unsafe { DeleteObject(self.0); } } }
    }
    struct Selected { hdc: Hdc, old: *mut c_void }
    impl Selected {
        unsafe fn new(hdc: Hdc, object: *mut c_void) -> Option<Self> {
            if object.is_null() { return None; }
            let old = SelectObject(hdc, object);
            if old.is_null() || old as isize == -1 { None } else { Some(Self { hdc, old }) }
        }
    }
    impl Drop for Selected {
        fn drop(&mut self) { unsafe { SelectObject(self.hdc, self.old); } }
    }
    struct Accelerator(*mut c_void);
    impl Drop for Accelerator {
        fn drop(&mut self) { if !self.0.is_null() { unsafe { DestroyAcceleratorTable(self.0); } } }
    }

    struct Gfx {
        hdc: Hdc,
        font: GdiOwned,
        font_bold: GdiOwned,
        old_bk: i32,
    }

    impl Gfx {
        unsafe fn new(hdc: Hdc, scale: f64) -> Gfx {
            let face = wide("Consolas");
            let h = -((11.0 * scale).round() as i32).max(9);
            let font = CreateFontW(
                h, 0, 0, 0, FW_NORMAL, 0, 0, 0, DEFAULT_CHARSET, 0, 0, 5, 0, face.as_ptr(),
            );
            let face2 = wide("Segoe UI");
            let h2 = -((12.0 * scale).round() as i32).max(10);
            let font_bold = CreateFontW(
                h2, 0, 0, 0, FW_BOLD, 0, 0, 0, DEFAULT_CHARSET, 0, 0, 5, 0, face2.as_ptr(),
            );
            let old_bk = SetBkMode(hdc, TRANSPARENT);
            Gfx {
                hdc,
                font: GdiOwned(font),
                font_bold: GdiOwned(font_bold),
                old_bk,
            }
        }

        unsafe fn text(&self, x: i32, y: i32, s: &str, color: u32, bold: bool) {
            let w = wide(s);
            let _font = Selected::new(self.hdc, if bold { self.font_bold.0 } else { self.font.0 });
            SetTextColor(self.hdc, color);
            TextOutW(self.hdc, x, y, w.as_ptr(), (w.len() - 1) as i32);
        }

        unsafe fn text_w(&self, s: &str) -> i32 {
            let w = wide(s);
            let _font = Selected::new(self.hdc, self.font.0);
            let mut size = Size { cx: 0, cy: 0 };
            GetTextExtentPoint32W(self.hdc, w.as_ptr(), (w.len() - 1) as i32, &mut size);
            size.cx
        }

        unsafe fn text_center(&self, cx: i32, y: i32, s: &str, color: u32) {
            let w = wide(s);
            let _font = Selected::new(self.hdc, self.font.0);
            let mut size = Size { cx: 0, cy: 0 };
            GetTextExtentPoint32W(self.hdc, w.as_ptr(), (w.len() - 1) as i32, &mut size);
            SetTextColor(self.hdc, color);
            TextOutW(self.hdc, cx - size.cx / 2, y, w.as_ptr(), (w.len() - 1) as i32);
        }

        unsafe fn line(&self, x1: i32, y1: i32, x2: i32, y2: i32, width: i32, color: u32) {
            let pen = GdiOwned(CreatePen(0, width, color));
            let Some(_selected) = Selected::new(self.hdc, pen.0) else { return; };
            MoveToEx(self.hdc, x1, y1, null_mut());
            LineTo(self.hdc, x2, y2);
        }

        unsafe fn fill(&self, r: Rect, color: u32) {
            let brush = GdiOwned(CreateSolidBrush(color));
            if !brush.0.is_null() { FillRect(self.hdc, &r, brush.0); }
        }

        unsafe fn frame(&self, r: Rect, color: u32) {
            let brush = GdiOwned(CreateSolidBrush(color));
            if !brush.0.is_null() { FrameRect(self.hdc, &r, brush.0); }
        }

        unsafe fn round_rect(&self, r: Rect, fill: u32, frame: u32, radius: i32) {
            let brush = GdiOwned(CreateSolidBrush(fill));
            let pen = GdiOwned(CreatePen(0, 1, frame));
            let Some(_b) = Selected::new(self.hdc, brush.0) else { return; };
            let Some(_p) = Selected::new(self.hdc, pen.0) else { return; };
            RoundRect(self.hdc, r.left, r.top, r.right, r.bottom, radius, radius);
        }
    }

    impl Drop for Gfx {
        fn drop(&mut self) {
            unsafe {
                if self.old_bk != 0 { SetBkMode(self.hdc, self.old_bk); }
            }
        }
    }

    /// Нарисовать одну цепь в прямоугольнике `area`.
    unsafe fn draw_rung(g: &Gfx, rung: &cioprg_ladder::model::Rung, area: Rect, zoom: f64, selected: Option<usize>, names: &Names, pan_x: i32, pan_y: i32) -> Vec<Rect> {
        let lay = layout_rung(rung);
        let mut hitboxes: Vec<Rect> = Vec::new();
        let fit = ((area.w() - 24) as f64 / lay.width.max(1.0)).min(1.5).max(0.3) * zoom;
        let s = fit;

        // центрируем по вертикали
        let h = lay.rows * ROW_H * s;
        let ox = area.left + 12 + (((area.w() - 24) as f64 - lay.width * s) / 2.0).max(0.0) as i32
            + pan_x;
        let oy = area.top + (((area.h() as f64 - h) / 2.0).max(6.0)) as i32 + pan_y;

        let px = |x: f64| ox + (x * s).round() as i32;
        let py = |y: f64| oy + ((y + 0.5) * ROW_H * s).round() as i32;

        for (i, prim) in lay.prims.iter().enumerate() {
            let is_sel = selected == Some(i);
            match prim {
                Prim::Wire { x1, y1, x2, y2 } => {
                    g.line(px(*x1), py(*y1), px(*x2), py(*y2), 1, colors().wire);
                }
                Prim::Rail { x, y1, y2 } => {
                    g.line(px(*x), py(*y1), px(*x), py(*y2), 2, colors().wire);
                }
                Prim::Contact {
                    x,
                    y,
                    negated,
                    label,
                    ..
                } => {
                    let cx = px(*x);
                    let cy = py(*y);
                    let l = cx + (36.0 * s) as i32;
                    let r = cx + (60.0 * s) as i32;
                    let bar = (9.0 * s) as i32;
                    g.line(cx, cy, l, cy, 1, colors().wire);
                    g.line(l, cy - bar, l, cy + bar, 2, colors().wire);
                    g.line(r, cy - bar, r, cy + bar, 2, colors().wire);
                    g.line(r, cy, cx + (CONTACT_W * s) as i32, cy, 1, colors().wire);
                    if *negated {
                        g.line(l, cy + bar, r, cy - bar, 2, colors().nc);
                    }
                    let color = if *negated { colors().nc } else { colors().text };
                    g.text_center((l + r) / 2, cy - (20.0 * s) as i32, label, color);
                    if let Some(name) = names.short(label) {
                        g.text_center((l + r) / 2, cy - (34.0 * s) as i32, name, colors().dim);
                    }
                    if is_sel {
                        g.frame(
                            Rect::new(cx, cy - (24.0 * s) as i32, cx + (CONTACT_W * s) as i32, cy + (14.0 * s) as i32),
                            colors().accent,
                        );
                    }
                    hitboxes.push(Rect::new(cx, cy - (24.0 * s) as i32, cx + (CONTACT_W * s) as i32, cy + (14.0 * s) as i32));
                }
                Prim::Coil {
                    x,
                    y,
                    negated,
                    label,
                    marker,
                    ..
                } => {
                    let cx = px(*x);
                    let cy = py(*y);
                    let l = cx + (30.0 * s) as i32;
                    let r = cx + (52.0 * s) as i32;
                    let hh = (11.0 * s) as i32;
                    g.line(cx, cy, l, cy, 1, colors().wire);
                    g.line(l, cy - hh, l - (8.0 * s) as i32, cy, 1, colors().wire);
                    g.line(l - (8.0 * s) as i32, cy, l, cy + hh, 1, colors().wire);
                    g.line(r, cy - hh, r + (8.0 * s) as i32, cy, 1, colors().wire);
                    g.line(r + (8.0 * s) as i32, cy, r, cy + hh, 1, colors().wire);
                    g.line(r, cy, cx + (COIL_W * s) as i32, cy, 1, colors().wire);
                    let color = if *negated { colors().nc } else { colors().accent };
                    g.text_center((l + r) / 2, cy - (20.0 * s) as i32, label, color);
                    if let Some(name) = names.short(label) {
                        g.text_center((l + r) / 2, cy - (34.0 * s) as i32, name, colors().dim);
                    }
                    if let Some(m) = marker {
                        g.text_center((l + r) / 2, cy + (14.0 * s) as i32, m, colors().accent);
                    }
                    let rect = Rect::new(cx, cy - (24.0 * s) as i32, cx + (COIL_W * s) as i32, cy + (16.0 * s) as i32);
                    if is_sel {
                        g.frame(rect, colors().accent);
                    }
                    hitboxes.push(rect);
                }
                Prim::Box {
                    x,
                    y,
                    w,
                    op,
                    reset_row,
                    title,
                    detail,
                    extra,
                    ..
                } => {
                    let left = px(*x);
                    let top = py(*y) - (22.0 * s) as i32;
                    let right = left + (*w * s) as i32;
                    let bottom = py(*y+reset_row.unwrap_or(0.0)) + (22.0 * s) as i32;
                    let rect = Rect::new(left, top, right, bottom);
                    g.round_rect(rect, colors().panel, colors().block, 4);
                    if let Some(reset)=reset_row {
                        g.text(left-(14.0*s) as i32,py(*y)-(14.0*s) as i32,"C",colors().block,true);
                        g.text(left-(14.0*s) as i32,py(*y+*reset)-(14.0*s) as i32,"R",colors().block,true);
                    }
                    if matches!(op.as_str(),"CNT"|"TMR") {g.text(right+(3.0*s) as i32,py(*y)-(14.0*s) as i32,"Q",colors().block,true);}
                    if !title.is_empty() {
                        g.text_center((left + right) / 2, top + (4.0 * s) as i32, title, colors().text);
                    }
                    g.text_center((left + right) / 2, top + (16.0 * s) as i32, detail, colors().block);
                    if !extra.is_empty() {
                        g.text_center((left + right) / 2, top + (28.0 * s) as i32, extra, colors().text);
                    }
                    if is_sel {
                        g.frame(Rect::new(left - 2, top - 2, right + 2, bottom + 2), colors().accent);
                    }
                    hitboxes.push(rect);
                }
            }
        }
        // подсветка выбранной строки
        if selected.is_some() {
            g.frame(area, colors().accent);
        }
        hitboxes
    }

    /// Многострочный текст с переносом по ширине панели.
    unsafe fn draw_paragraph(g: &Gfx, x: i32, y: i32, width: i32, lines: &[String], color: u32) -> i32 {
        let mut cy = y;
        for line in lines {
            let mut current = String::new();
            for word in line.split(' ') {
                let probe = if current.is_empty() {
                    word.to_string()
                } else {
                    format!("{} {}", current, word)
                };
                if g.text_w(&probe) > width && !current.is_empty() {
                    g.text(x, cy, &current, color, false);
                    cy += 17;
                    current = word.to_string();
                } else {
                    current = probe;
                }
            }
            if !current.is_empty() {
                g.text(x, cy, &current, color, false);
                cy += 17;
            }
            cy += 2;
        }
        cy
    }

    fn wrap(text: &str, width_chars: usize) -> Vec<String> {
        let mut out = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_whitespace() {
                if line.len() + word.len() + 1 > width_chars && !line.is_empty() {
                    out.push(std::mem::take(&mut line));
                }
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(word);
            }
            out.push(line);
        }
        out
    }

    // ------------------------------------------------------------ info

    fn contact_info(app: &App, label: &str, negated: bool) -> String {
        let addr = label.trim_start_matches('#');
        let mut text = String::new();
        if let Some(sig) = app.index.as_ref().and_then(|i| i.get(addr)) {
            text.push_str(&format!(
                "Адрес {} ({}).\nЧтений: {}, записей: {}, строк: {}.",
                sig.addr,
                sig.kind.ru(),
                sig.reads(),
                sig.writes(),
                sig.rungs().len()
            ));
            if let Some(first) = sig.uses.first() {
                text.push_str(&format!("\nПервое использование: строка {}.", first.line));
            }
        } else {
            text.push_str(&format!("Адрес {} в программе не найден.", addr));
        }
        if negated {
            text.push_str("\nКонтакт нормально закрытый: условие истинно при выключенном сигнале.");
        }
        text
    }

    fn coil_info(app: &App, label: &str) -> String {
        let addr = label.trim_start_matches('#');
        match app.index.as_ref().and_then(|i| i.get(addr)) {
            Some(sig) => format!(
                "Адрес {} ({}).\nЗаписей: {}, чтений: {}, строк: {}.",
                sig.addr,
                sig.kind.ru(),
                sig.writes(),
                sig.reads(),
                sig.rungs().len()
            ),
            None => format!("Адрес {} в программе не найден.", addr),
        }
    }

    // ----------------------------------------------------------- paint

    unsafe fn apply_zoom(app: &mut App, command: usize) {
        app.zoom = zoom_value(app.zoom, command);
        InvalidateRect(app.hwnd, null(), 1);
    }

    unsafe fn draw_zoom_buttons(g: &Gfx, area: Rect, zoom: f64) {
        let Some(buttons) = zoom_buttons(area) else { return };
        let label = zoom_label(zoom);
        for (rect, cmd) in buttons {
            let (text, disabled) = match cmd {
                CMD_ZOOM_OUT => ("−", zoom <= ZOOM_MIN),
                CMD_ZOOM_IN => ("+", zoom >= ZOOM_MAX),
                _ => (label.as_str(), false),
            };
            g.round_rect(rect, button_fill(rect,disabled,false), colors().line, 5);
            g.text_center((rect.left + rect.right) / 2, rect.top + 6,
                text, if disabled { colors().dim } else { colors().accent });
        }
    }

    // Векторная пиктограмма раскрытой книги, без сторонних шрифтов/библиотек.
    unsafe fn draw_library_button(g: &Gfx, client: Rect) {
        let Some(r) = library_button(client) else { return };
        g.round_rect(r, button_fill(r,false,false), colors().line, 5);
        let cx = (r.left + r.right) / 2;
        let cy = (r.top + r.bottom) / 2;
        let c = colors().accent;
        g.line(cx - 10, cy - 8, cx - 10, cy + 6, 1, c);
        g.line(cx - 10, cy - 8, cx, cy - 5, 1, c);
        g.line(cx - 10, cy + 6, cx, cy + 9, 1, c);
        g.line(cx, cy - 5, cx, cy + 9, 1, c);
        g.line(cx, cy - 5, cx + 10, cy - 8, 1, c);
        g.line(cx + 10, cy - 8, cx + 10, cy + 6, 1, c);
        g.line(cx + 10, cy + 6, cx, cy + 9, 1, c);
        g.line(cx - 7, cy - 3, cx - 3, cy - 2, 1, c);
        g.line(cx + 3, cy - 2, cx + 7, cy - 3, 1, c);
        g.line(cx - 7, cy + 1, cx - 3, cy + 2, 1, c);
        g.line(cx + 3, cy + 2, cx + 7, cy + 1, 1, c);
    }

    unsafe fn draw_note_icon(g:&Gfx,r:Rect,has:bool,pending:bool,disabled:bool) {
        g.round_rect(r,button_fill(r,disabled,has),colors().line,4);
        let c=if disabled {colors().dim} else {colors().accent};
        let x=r.left+6;let y=r.top+6;
        g.frame(Rect::new(x,y,r.right-6,r.bottom-8),c);
        g.line(x+3,r.bottom-8,x+3,r.bottom-4,1,c);
        g.line(x+3,r.bottom-4,x+8,r.bottom-8,1,c);
        g.text_center((r.left+r.right)/2,y,if has {"•"} else if pending {"?"} else {"+"},c);
    }
    unsafe fn paint(hwnd: Hwnd, app: &App) {
        let Some(paint) = PaintSession::begin(hwnd) else { return; };
        let hdc = paint.hdc;
        let mut client = Rect::default();
        GetClientRect(hwnd, &mut client);

        let g = Gfx::new(hdc, 1.0);

        g.fill(client, colors().bg);

        let toolbar = Rect::new(0, 0, client.w(), TOOLBAR_H);
        g.fill(toolbar, colors().header);
        g.line(0, TOOLBAR_H - 1, client.w(), TOOLBAR_H - 1, 1, colors().line);
        g.text(10, 14, "Поиск:", colors().dim, true);
        draw_library_button(&g, client);

        let bottom_top = client.bottom - app.bottom_h;
        let ladder_area = Rect::new(app.left_w, TOOLBAR_H, client.right - app.right_w, bottom_top);
        let info_area = Rect::new(client.right - app.right_w, TOOLBAR_H, client.right, client.bottom);
        let mnemonic_area = Rect::new(0, bottom_top, client.right - app.right_w, client.bottom);

        g.fill(ladder_area, colors().canvas);
        g.fill(Rect::new(ladder_area.left,ladder_area.top,ladder_area.right,(ladder_area.top+LADDER_HEADER_H).min(ladder_area.bottom)),colors().header);
        g.frame(ladder_area, colors().line);

        // Шапка не масштабируется; чертёж ограничен своим viewport.
        if ladder_area.w() >= 320 && ladder_area.h() >= LADDER_HEADER_H {
            if let Some((sec, idx)) = app.current() {
                if let Some(program) = &app.program {
                    if let Some(section) = program.sections.get(sec) {
                        let text = format!("{} · строка {}", section.title, idx);
                        let saved = SaveDC(hdc);
                        if saved != 0 {
                            IntersectClipRect(hdc, ladder_area.left + 6, ladder_area.top,
                                ladder_area.right - 192, ladder_area.top + LADDER_HEADER_H);
                            g.text(ladder_area.left + 14, ladder_area.top + 10, &text, colors().dim, true);
                            RestoreDC(hdc, saved);
                        }
                    }
                }
            }
        }
        draw_zoom_buttons(&g, ladder_area, app.zoom);
        if let (Some(r),Some((sec,idx)))=(network_button(ladder_area),app.current()) {
            draw_note_icon(&g,r,bound_note(app,sec,idx).is_some(),app.notes.network(sec,idx).is_some(),app.notes_read_error);
        }
        let inner = ladder_content(ladder_area);
        if inner.w() > 24 && inner.h() > 0 {
            let saved = SaveDC(hdc);
            if saved != 0 {
                IntersectClipRect(hdc, inner.left, inner.top, inner.right, inner.bottom);
                if let Some(rung) = app.rung() {
                    draw_rung(&g, rung, inner, app.zoom, app.sel_prim, &app.names,
                        app.pan_x, app.pan_y);
                } else {
                    g.text(inner.left + 14, inner.top + 14, "Откройте файл CIO (меню Файл)", colors().dim, false);
                }
                RestoreDC(hdc, saved);
            }
        }

        if let (Some(addr),Some(button))=(selected_address(app),signal_button(info_area)) {
            let body=Rect::new(info_area.left,info_area.top+36,info_area.right,info_area.bottom);
            g.fill(info_area,colors().panel);
            let saved=SaveDC(hdc);
            if saved!=0 {
                IntersectClipRect(hdc,body.left,body.top,body.right,body.bottom);
                draw_info_new(&g,app,body);
                RestoreDC(hdc,saved);
            }
            g.text(info_area.left+12,info_area.top+10,"Комментарий к сигналу",colors().dim,true);
            draw_note_icon(&g,button,app.notes.signal(&addr).is_some(),false,app.notes_read_error);
        } else { draw_info_new(&g,app,info_area); }
        draw_bottom(&g, app, mnemonic_area);

    }

    // --------------------------------------------------------- interaction

    unsafe fn select_entry(app: &mut App, index: usize) {
        if index >= app.entries.len() {
            return;
        }
        app.sel = index;
        app.source_line = None;
        app.mn_scroll = 0;
        app.sel_prim = None;
        app.sel_param = None;
        app.scroll = 0;
        if let Some(pos) = app.list_map.iter().position(|m| *m == Some(index)) {
            SendMessageW(app.list, 0x0186, pos, 0); // LB_SETCURSEL
        }
        if app.hist.get(app.hist_pos) != Some(&index) {
            app.hist.truncate(app.hist_pos + 1);
            app.hist.push(index);
            app.hist_pos = app.hist.len() - 1;
        }
        InvalidateRect(app.hwnd, null(), 1);
    }

    unsafe fn jump_to_rung(app: &mut App, rung_global: usize) {
        // global номер цепи == позиция в entries + 1
        if rung_global >= 1 && rung_global <= app.entries.len() {
            select_entry(app, rung_global - 1);
        }
    }

    fn source_rows(rung: &cioprg_ladder::model::Rung) -> Vec<&cioprg_ladder::model::Instr> {
        let mut rows:Vec<_>=rung.instrs.iter().chain(rung.all_condition_instrs()).collect();
        rows.sort_by_key(|i|i.line);
        rows.dedup_by_key(|i|i.line);
        rows
    }
    unsafe fn select_hit(app:&mut App,index:usize) {
        let Some(hit)=app.hits.get(index).cloned() else {return};
        app.hit_pos=Some(index);
        jump_to_rung(app,hit.rung);
        app.source_line=Some(hit.line);
        app.mn_scroll=app.rung().and_then(|r|source_rows(r).iter().position(|i|i.line==hit.line)).unwrap_or(0) as i32;
        let visible=((app.bottom_h-78)/18).max(1) as usize;
        let start=app.hits_scroll.max(0) as usize;
        if index<start {app.hits_scroll=index as i32;}
        else if index>=start+visible {app.hits_scroll=(index+1-visible) as i32;}
        InvalidateRect(app.hwnd,null(),1);
    }
    unsafe fn run_search(app: &mut App) {
        let Some(program) = &app.program else { return };
        let Some(index) = &app.index else { return };
        let mut buffer=vec![0u16;GetWindowTextLengthW(app.edit).max(0) as usize+1];
        let len=GetWindowTextW(app.edit,buffer.as_mut_ptr(),buffer.len() as i32);
        let query=String::from_utf16_lossy(&buffer[..len.max(0) as usize]);
        app.query=query.clone();
        app.hits=search::run(program,index,&query);
        app.hits_scroll=0;
        app.hit_pos=None;
        app.source_line=None;
        app.tab=Tab::Search;
        if !app.hits.is_empty(){select_hit(app,0);}
        InvalidateRect(app.hwnd,null(),1);
    }
    unsafe fn step_hit(app:&mut App,delta:isize) {
        if app.hits.is_empty(){return;}
        let len=app.hits.len() as isize;
        let next=match app.hit_pos {Some(p)=>(p as isize+delta).rem_euclid(len) as usize,None=>if delta<0{len as usize-1}else{0}};
        select_hit(app,next);
    }
    unsafe fn on_click(hwnd: Hwnd, app: &mut App, x: i32, y: i32) {
        let mut client = Rect::default();
        GetClientRect(hwnd, &mut client);
        if library_button(client).is_some_and(|r| r.contains(x, y)) {
            show_library(hwnd, app.lang);
            return;
        }
        let info=Rect::new(client.right-app.right_w,TOOLBAR_H,client.right,client.bottom);
        if signal_button(info).is_some_and(|r| r.contains(x,y)) {
            if let Some(addr)=selected_address(app) {edit_note(app,NoteTarget::Signal(addr),false);return;}
        }
        if handle_panel_click(hwnd, app, x, y, client) {
            return;
        }
        let bottom_top = client.bottom - app.bottom_h;
        let ladder_area = Rect::new(app.left_w, TOOLBAR_H, client.right - app.right_w, bottom_top);
        if network_button(ladder_area).is_some_and(|r|r.contains(x,y)) {
            if let Some((sec,idx))=app.current() {edit_note(app,NoteTarget::Network(sec,idx),false);}
            return;
        }
        if let Some(command) = zoom_hit(ladder_area, x, y) {
            apply_zoom(app, command);
            return;
        }
        let area = ladder_content(ladder_area);
        if !area.contains(x, y) || area.w() <= 24 {
            return;
        }
        app.source_line=None;
        match ladder_hit(hwnd,app,area,x,y) {
            Some((p,a)) if app.sel_prim==Some(p) && app.sel_param==a => {app.sel_prim=None;app.sel_param=None;}
            Some((p,a))=>{app.sel_prim=Some(p);app.sel_param=a;}
            None=>{app.sel_prim=None;app.sel_param=None;}
        }
        InvalidateRect(hwnd,null(),1);
    }
    unsafe fn ladder_hit(hwnd:Hwnd,app:&App,area:Rect,x:i32,y:i32)->Option<(usize,Option<usize>)> {
        if !area.contains(x,y)||area.w()<=24{return None;}
        let lay=layout_rung(app.rung()?);
        let fit=((area.w()-24) as f64 / lay.width.max(1.0)).min(1.5).max(0.3)*app.zoom;
        let h=lay.rows*ROW_H*fit;
        let ox=area.left+12+(((area.w()-24) as f64-lay.width*fit)/2.0).max(0.0) as i32+app.pan_x;
        let oy=area.top+(((area.h() as f64-h)/2.0).max(6.0)) as i32+app.pan_y;
        let px=|v:f64|ox+(v*fit).round() as i32;
        let py=|v:f64|oy+((v+0.5)*ROW_H*fit).round() as i32;
        let mut best:Option<(i32,usize,Rect)>=None;
        for (i,prim) in lay.prims.iter().enumerate() {
            let r=match prim {
                Prim::Contact{x,y,..}=>Rect::new(px(*x),py(*y)-(24.0*fit) as i32,px(*x)+(CONTACT_W*fit) as i32,py(*y)+(14.0*fit) as i32),
                Prim::Coil{x,y,..}=>Rect::new(px(*x),py(*y)-(24.0*fit) as i32,px(*x)+(COIL_W*fit) as i32,py(*y)+(16.0*fit) as i32),
                Prim::Box{x,y,w,reset_row,..}=>{let top=py(*y)-(22.0*fit) as i32;Rect::new(px(*x),top,px(*x)+(*w*fit) as i32,py(*y+reset_row.unwrap_or(0.0))+(22.0*fit) as i32)}
                _=>continue,
            };
            if r.contains(x,y) {
                let d=(x-(r.left+r.w()/2)).abs()+(y-(r.top+r.h()/2)).abs();
                if best.as_ref().is_none_or(|(old,_,_)|d<*old){best=Some((d,i,r));}
            }
        }
        let (_,i,rect)=best?;
        let mut param=None;
        if let Prim::Box{title,extra,writes,args,..}=&lay.prims[i] {
            let band=if y<rect.top+(15.0*fit) as i32{Some(false)}else if y>=rect.top+(27.0*fit) as i32{Some(true)}else{None};
            if let Some(write)=band {
                let line=if write{extra}else{title};
                let hdc=GetDC(hwnd);
                if !hdc.is_null(){
                    {
                        let g=Gfx::new(hdc,1.0);
                        let mut left=(rect.left+rect.right)/2-g.text_w(line)/2;
                        for (k,seg) in line.split(", ").enumerate(){
                            let width=g.text_w(seg);
                            if x>=left&&x<left+width{
                                param=writes.iter().enumerate().filter(|(_,w)|**w==write).nth(k).map(|(j,_)|j)
                                    .filter(|j|args.get(*j).is_some_and(|v|v==seg));
                                break;
                            }
                            left+=width+g.text_w(", ");
                        }
                    }
                    ReleaseDC(hwnd,hdc);
                }
            }
        }
        Some((i,param))
    }

    // --------------------------------------------------------- window proc


    /// Дочерние элементы принадлежат родительскому окну; вложенные уведомления защищены dispatch.
    unsafe fn create_children(hwnd: Hwnd, app: &mut App) -> bool {
                let mut client = Rect::default();
                GetClientRect(hwnd, &mut client);
                let instance = GetModuleHandleW(null());
                let edit = CreateWindowExW(
                    0,
                    wide("EDIT").as_ptr(),
                    wide("").as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_LEFT | ES_AUTOHSCROLL,
                    SEARCH_X,
                    10,
                    search_width(client),
                    26,
                    hwnd,
                    ID_EDIT as usize as *mut c_void,
                    instance,
                    null_mut(),
                );
                let list = CreateWindowExW(
                    0,
                    wide("LISTBOX").as_ptr(),
                    wide("").as_ptr(),
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_BORDER
                        | WS_VSCROLL
                        | LBS_NOTIFY
                        | LBS_NOINTEGRALHEIGHT
                        | LBS_DISABLENOSCROLL | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS,
                    0,
                    TOOLBAR_H,
                    app.left_w,
                    400,
                    hwnd,
                    ID_LIST as usize as *mut c_void,
                    instance,
                    null_mut(),
                );
                if edit.is_null() || list.is_null() { return false; }
                app.edit = edit;
                app.list = list;
                let font = GetStockObject(17); // DEFAULT_GUI_FONT: без CreateFontW
                SendMessageW(list, 0x0030, font as usize, 1);
                SendMessageW(edit, 0x0030, font as usize, 1);
                true
    }

    unsafe extern "system" fn window_proc(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize {
        if msg==WM_NCDESTROY{MAIN_WINDOW.with(|w|{if w.get()==hwnd{w.set(null_mut());}});HOVER.with(|h|h.set(None));}
        if let Some(result)=appearance_message(hwnd,msg,wparam,lparam){return result;}
        dispatch(hwnd, msg, wparam, lparam, main_message)
    }

    unsafe fn main_message(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize, app: &mut App) -> isize {
        match msg {
            WM_CREATE => {
                app.hwnd = hwnd;
                if !create_children(hwnd, app) { return -1; }
                MAIN_WINDOW.with(|w|w.set(hwnd));
                rebuild_menu(hwnd);
                refresh_appearance(hwnd);
                0
            }
            WM_SIZE => {
                let mut client = Rect::default();
                GetClientRect(hwnd, &mut client);
                if !app.edit.is_null() {
                    SetWindowPos(app.edit, null_mut(), SEARCH_X, 10, search_width(client), 26, 0);
                }
                if !app.list.is_null() {
                    let h = (client.bottom - app.bottom_h - TOOLBAR_H).max(50);
                    SetWindowPos(app.list, null_mut(), 0, TOOLBAR_H, app.left_w, h, 0);
                }
                let _ = client;
                InvalidateRect(hwnd, null(), 1);
                0
            }
            WM_PAINT => {
                paint(hwnd, app);
                0
            }
            WM_MOUSEWHEEL => {
                let delta = ((wparam >> 16) & 0xffff) as i16 as i32 / 120;
                let mut pt = Point {
                    x: (lparam & 0xffff) as i16 as i32,
                    y: ((lparam >> 16) & 0xffff) as i16 as i32,
                };
                ScreenToClient(hwnd, &mut pt);
                let mut client = Rect::default();
                GetClientRect(hwnd, &mut client);
                let bottom_top = client.bottom - app.bottom_h;
                let ladder = Rect::new(app.left_w, TOOLBAR_H, client.right - app.right_w, bottom_top);
                let info = Rect::new(client.right - app.right_w, TOOLBAR_H, client.right, client.bottom);
                let ctrl = GetKeyState(0x11) < 0;
                let shift = GetKeyState(0x10) < 0;
                if ladder.contains(pt.x, pt.y) {
                    if ctrl {
                        app.zoom = (app.zoom + delta as f64 * 0.1).clamp(ZOOM_MIN, ZOOM_MAX);
                    } else if shift {
                        app.pan_x += delta * 40;
                    } else {
                        app.pan_y += delta * 40;
                    }
                    InvalidateRect(hwnd, null(), 1);
                    return 0;
                }
                if info.contains(pt.x, pt.y) {
                    app.info_scroll = (app.info_scroll - delta * 24).max(0);
                    InvalidateRect(hwnd, null(), 1);
                    return 0;
                }
                if pt.y >= bottom_top {
                    let step = -delta;
                    match app.tab {
                        Tab::Signals => {
                            let total = signal_rows(app).len() as i32;
                            let visible = ((app.bottom_h - 60) / 18).max(1);
                            app.sig_scroll = (app.sig_scroll + step).clamp(0, (total - visible).max(0));
                        }
                        Tab::Mnemonics => {
                            let total = app.rung().map(|r| source_rows(r).len() as i32).unwrap_or(0);
                            let visible = ((app.bottom_h - 40) / 17).max(1);
                            app.mn_scroll = (app.mn_scroll + step).clamp(0, (total - visible).max(0));
                        }
                        Tab::Search => {
                            let total = app.hits.len() as i32;
                            let visible = ((app.bottom_h - 56) / 18).max(1);
                            app.hits_scroll =
                                (app.hits_scroll + step).clamp(0, (total - visible).max(0));
                        }
                        Tab::Messages => {}
                    }
                    InvalidateRect(hwnd, null(), 1);
                }
                0
            }
            WM_MOUSELEAVE => {
                HOVER.with(|h|h.set(None));
                InvalidateRect(hwnd,null(),0);
                0
            }
            WM_MOUSEMOVE => {
                let x=(lparam&0xffff) as i16 as i32;
                let y=((lparam>>16)&0xffff) as i16 as i32;
                let previous=HOVER.with(|h|h.replace(Some((x,y))));
                if previous.is_none(){
                    let mut track=TrackMouse{size:std::mem::size_of::<TrackMouse>() as u32,flags:2,hwnd,hover_time:0};
                    TrackMouseEvent(&mut track);
                }
                if previous!=Some((x,y))&&!app.panning&&app.drag.is_none(){
                    let mut client=Rect::default();GetClientRect(hwnd,&mut client);
                    let ladder=Rect::new(app.left_w,TOOLBAR_H,client.right-app.right_w,client.bottom-app.bottom_h);
                    let info=Rect::new(client.right-app.right_w,TOOLBAR_H,client.right,client.bottom);
                    let mut buttons=Vec::new();
                    buttons.extend(library_button(client));buttons.extend(network_button(ladder));buttons.extend(signal_button(info));
                    if let Some(zoom)=zoom_buttons(ladder){buttons.extend(zoom.into_iter().map(|(r,_)|r));}
                    for r in buttons{
                        let before=previous.is_some_and(|(px,py)|r.contains(px,py));
                        if before!=r.contains(x,y){InvalidateRect(hwnd,&r,0);}
                    }
                }
                if app.panning {
                    let x = (lparam & 0xffff) as i16 as i32;
                    let y = ((lparam >> 16) & 0xffff) as i16 as i32;
                    app.pan_x += x - app.drag_point.0;
                    app.pan_y += y - app.drag_point.1;
                    app.drag_point = (x, y);
                    InvalidateRect(hwnd, null(), 1);
                    return 0;
                }
                if let Some(which) = app.drag {
                    let x = (lparam & 0xffff) as i16 as i32;
                    let y = ((lparam >> 16) & 0xffff) as i16 as i32;
                    let mut client = Rect::default();
                    GetClientRect(hwnd, &mut client);
                    match which {
                        1 => app.left_w = x.clamp(160, (client.right - 400).max(200)),
                        2 => app.right_w = (client.right - x).clamp(220, (client.right - 400).max(260)),
                        _ => app.bottom_h = (client.bottom - y).clamp(80, (client.bottom - 200).max(120)),
                    }
                    if !app.list.is_null() {
                        let h = (client.bottom - app.bottom_h - TOOLBAR_H).max(50);
                        SetWindowPos(app.list, null_mut(), 0, TOOLBAR_H, app.left_w, h, 0);
                    }
                    InvalidateRect(hwnd, null(), 1);
                }
                0
            }
            WM_MBUTTONDOWN => {
                app.panning = true;
                app.drag_point = (
                    (lparam & 0xffff) as i16 as i32,
                    ((lparam >> 16) & 0xffff) as i16 as i32,
                );
                SetCapture(hwnd);
                0
            }
            WM_MBUTTONUP => {
                app.panning = false;
                ReleaseCapture();
                0
            }
            WM_LBUTTONUP => {
                if app.drag.take().is_some() {
                    ReleaseCapture();
                    InvalidateRect(hwnd, null(), 1);
                }
                0
            }
            WM_CONTEXTMENU => {
                context_menu(hwnd,app,wparam as Hwnd,Point{x:(lparam & 0xffff) as i16 as i32,y:((lparam>>16)&0xffff) as i16 as i32});
                0
            }
            WM_LBUTTONDOWN => {
                {
                    let x = (lparam & 0xffff) as i16 as i32;
                    let y = ((lparam >> 16) & 0xffff) as i16 as i32;
                    let mut client = Rect::default();
                    GetClientRect(hwnd, &mut client);
                    if y > TOOLBAR_H {
                        if (x - app.left_w).abs() <= SPLIT_GRAB {
                            app.drag = Some(1);
                            SetCapture(hwnd);
                            return 0;
                        }
                        if (x - (client.right - app.right_w)).abs() <= SPLIT_GRAB {
                            app.drag = Some(2);
                            SetCapture(hwnd);
                            return 0;
                        }
                        if (y - (client.bottom - app.bottom_h)).abs() <= SPLIT_GRAB {
                            app.drag = Some(3);
                            SetCapture(hwnd);
                            return 0;
                        }
                    }
                }
                on_click(hwnd, app, (lparam & 0xffff) as i16 as i32, ((lparam >> 16) & 0xffff) as i16 as i32);
                0
            }
            WM_COMMAND => {
                let id = wparam & 0xffff;
                let code = (wparam >> 16) & 0xffff;
                if id == ID_FIND as usize {
                    run_search(app);
                    InvalidateRect(hwnd, null(), 1);
                    return 0;
                }
                if id == ID_PREV as usize {
                    step_hit(app, -1);
                    return 0;
                }
                if id == ID_NEXT as usize {
                    step_hit(app, 1);
                    return 0;
                }
                if id == ID_LIST as usize && code == 1 {
                    // LBN_SELCHANGE
                    let sel = SendMessageW(app.list, 0x0188, 0, 0); // LB_GETCURSEL
                    if sel >= 0 {
                        if let Some(Some(entry)) = app.list_map.get(sel as usize) {
                            select_entry(app, *entry);
                        }
                    }
                    return 0;
                }
                if appearance_command(hwnd,id){return 0;}
                match id {
                    CMD_OPEN => {
                        if let Some(path) = pick_file(hwnd) {
                            load_file(app, &path);
                        }
                    }
                    CMD_RELOAD => {
                        if let Some(path) = app.file.clone() {
                            load_file(app, &path);
                        }
                    }
                    CMD_EXIT => { DestroyWindow(hwnd); }
                    CMD_FIND => {
                        SetFocus(app.edit);
                    }
                    CMD_NEXT => step_hit(app, 1),
                    CMD_PREV => step_hit(app, -1),
                    CMD_ZOOM_IN | CMD_ZOOM_OUT | CMD_ZOOM_RESET => apply_zoom(app, id),
                    CMD_LIBRARY => show_library(hwnd, app.lang),
                    CMD_NOTE_NET => {
                        if let Some((sec,idx))=app.current(){edit_note(app,NoteTarget::Network(sec,idx),false);}
                    }
                    CMD_NOTE_SIG => {
                        if let Some(a)=selected_address(app){edit_note(app,NoteTarget::Signal(a),false);}
                    }
                    CMD_BACK => {
                        if app.hist_pos > 0 {
                            app.hist_pos -= 1;
                            let idx = app.hist[app.hist_pos];
                            select_entry_quiet(app, idx);
                        }
                    }
                    CMD_FORWARD => {
                        if app.hist_pos + 1 < app.hist.len() {
                            app.hist_pos += 1;
                            let idx = app.hist[app.hist_pos];
                            select_entry_quiet(app, idx);
                        }
                    }
                    CMD_LANG => {
                        app.lang = match app.lang {
                            Lang::Ru => Lang::En,
                            Lang::En => Lang::Ru,
                        };
                        InvalidateRect(hwnd, null(), 1);
                    }
                    CMD_CSV => export_csv(app),
                    CMD_NAMES => {
                        if let Some(path) = pick_names(hwnd) {
                            match Names::load_with(&path, 4) {
                                Ok(n) => {
                                    let count = n.len();
                                    app.names.merge(&n);
                                    InvalidateRect(hwnd, null(), 1);
                                    message(
                                        hwnd,
                                        &format!("Загружено имён: {} ({})", count, path.display()),
                                        false,
                                    );
                                }
                                Err(e) => message(hwnd, &format!("Не удалось прочитать файл имён:\n{}", e), true),
                            }
                        }
                    }
                    CMD_TAB_MNEM => {
                        app.tab = Tab::Mnemonics;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    CMD_TAB_SIG => {
                        app.tab = Tab::Signals;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    CMD_TAB_SRCH => {
                        app.tab = Tab::Search;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    CMD_SORT_ADDR => {
                        app.sort = SortMode::Address;
                        app.tab = Tab::Signals;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    CMD_SORT_READS => {
                        app.sort = SortMode::Reads;
                        app.tab = Tab::Signals;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    CMD_SORT_WRITES => {
                        app.sort = SortMode::Writes;
                        app.tab = Tab::Signals;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    CMD_SORT_USES => {
                        app.sort = SortMode::Uses;
                        app.tab = Tab::Signals;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    CMD_FILTER_ALL => {
                        app.filter = KindFilter::All;
                        app.tab = Tab::Signals;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    CMD_FILTER_BIT => {
                        app.filter = KindFilter::Bit;
                        app.tab = Tab::Signals;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    CMD_FILTER_REG => {
                        app.filter = KindFilter::Register;
                        app.tab = Tab::Signals;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    CMD_FILTER_WORD => {
                        app.filter = KindFilter::Word;
                        app.tab = Tab::Signals;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    CMD_ABOUT => {
                        let text = format!(
                            "cioprg-ladder {}\n\nПросмотр и анализ Ladder YASKAWA YRC1000 (CIOPRG.LST).\n\
                             Слева — список строк, в центре — схема, справа — информация об элементе и\n\
                             справка по инструкции (YRC1000 Basic Information, гл. 12),\n\
                             снизу — мнемоники и таблица сигналов.\n\n\
                             F1 — библиотека инструкций, F3 / Shift+F3 — поиск,\n\
                             F7 / F8 / F9 — вкладки, Ctrl+M — комментарий к строке.",
                            APP_VERSION
                        );
                        message(hwnd, &text, false);
                    }
                    _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
                }
                0
            }
            WM_KEYDOWN => {
                match wparam {
                    0x70 => show_library(hwnd, app.lang),
                    0x76 => {
                        app.tab = Tab::Mnemonics;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    0x77 => {
                        app.tab = Tab::Signals;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    0x78 => {
                        app.tab = Tab::Search;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    VK_F3 => step_hit(app, if key_shift_down() { -1 } else { 1 }),
                    VK_F5 => {
                        if let Some(path) = app.file.clone() {
                            load_file(app, &path);
                        }
                    }
                    VK_RETURN => run_search(app),
                    VK_OEM_PLUS => apply_zoom(app, CMD_ZOOM_IN),
                    VK_OEM_MINUS => apply_zoom(app, CMD_ZOOM_OUT),
                    _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
                }
                0
            }
            WM_VSCROLL => {
                let _ = wparam;
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    fn key_shift_down() -> bool {
        unsafe { GetKeyState(0x10) < 0 }
    }

    #[repr(C)]
    struct Accel {
        f_virt: u8,
        key: u16,
        cmd: u16,
    }
    const _: () = assert!(std::mem::size_of::<Accel>() == 6);

    const FVIRTKEY: u8 = 1;
    const FCONTROL: u8 = 8;
    const FSHIFT: u8 = 4;
    const FALT: u8 = 0x10;


    #[link(name = "user32")]
    extern "system" {
        fn CreateAcceleratorTableW(table: *const Accel, count: i32) -> *mut c_void;
        fn TranslateAcceleratorW(hwnd: Hwnd, table: *mut c_void, msg: *const Msg) -> i32;
        fn ScreenToClient(hwnd: Hwnd, point: *mut Point) -> i32;
        fn SetCapture(hwnd: Hwnd) -> Hwnd;
        fn ReleaseCapture() -> i32;
        fn SetWindowPos(hwnd: Hwnd, after: Hwnd, x: i32, y: i32, cx: i32, cy: i32, flags: u32) -> i32;
        fn GetKeyState(key: i32) -> i16;
    }


    // ================================================== этапы 4-6: панели

    unsafe fn select_entry_quiet(app: &mut App, index: usize) {
        if index >= app.entries.len() {
            return;
        }
        app.sel = index;
        app.source_line = None;
        app.mn_scroll = 0;
        app.sel_prim = None;
        app.sel_param = None;
        app.sig_scroll = 0;
        if let Some(pos) = app.list_map.iter().position(|m| *m == Some(index)) {
            SendMessageW(app.list, 0x0186, pos, 0);
        }
        InvalidateRect(app.hwnd, null(), 1);
    }

    struct SigRow {
        addr: String,
        kind: &'static str,
        name: String,
        comment: String,
        reads: usize,
        writes: usize,
        rows: String,
    }

    fn signal_rows(app: &App) -> Vec<SigRow> {
        let Some(index) = &app.index else {
            return Vec::new();
        };
        let mut rows: Vec<SigRow> = index
            .iter()
            .filter(|s| match app.filter {
                KindFilter::All => true,
                KindFilter::Bit => s.kind == cioprg_ladder::signals::Kind::Bit,
                KindFilter::Register => s.kind == cioprg_ladder::signals::Kind::Register,
                KindFilter::Word => s.kind == cioprg_ladder::signals::Kind::Word,
            })
            .map(|s| {
                let mut list: Vec<String> = s.rungs().iter().map(|r| r.to_string()).collect();
                if list.len() > 12 {
                    list.truncate(12);
                    list.push("…".to_string());
                }
                SigRow {
                    addr: if s.kind == cioprg_ladder::signals::Kind::Bit { format!("#{}", s.addr) } else { s.addr.clone() },
                    kind: s.kind.ru(),
                    name: short_name(app, &s.addr),
                    comment: app
                        .notes
                        .signal(&s.addr)
                        .map(|c| c.to_string())
                        .or_else(|| app.names.long(&s.addr).map(|c| c.to_string()))
                        .unwrap_or_default(),
                    reads: s.reads(),
                    writes: s.writes(),
                    rows: list.join(", "),
                }
            })
            .collect();
        match app.sort {
            SortMode::Address => rows.sort_by(|a, b| a.addr.cmp(&b.addr)),
            SortMode::Reads => rows.sort_by(|a, b| b.reads.cmp(&a.reads)),
            SortMode::Writes => rows.sort_by(|a, b| b.writes.cmp(&a.writes)),
            SortMode::Uses => rows.sort_by(|a, b| (b.reads + b.writes).cmp(&(a.reads + a.writes))),
        }
        rows
    }

    unsafe fn refresh_list(app: &mut App) {
        let handle = app.list;
        SendMessageW(handle, 0x0184, 0, 0); // LB_RESETCONTENT
        for (text, entry) in &app.list_items {
            let mut line = text.clone();
            if let Some(entry) = entry {
                let e = &app.entries[*entry];
                if let Some(note)=bound_note(app,e.section,e.index){
                    line.push_str("  [*] ");line.push_str(note.lines().next().unwrap_or(""));
                }else if app.notes.network(e.section,e.index).is_some(){line.push_str("  [?]");}
            }
            let w = wide(&line);
            SendMessageW(handle, 0x0180, 0, w.as_ptr() as isize); // LB_ADDSTRING
        }
        if let Some(pos) = app.list_map.iter().position(|m| *m == Some(app.sel)) {
            SendMessageW(handle, 0x0186, pos, 0);
        }
    }

    fn short_name(app: &App, addr: &str) -> String {
        match app.names.get(addr) {
            Some(e) if !e.short.is_empty() => e.short.clone(),
            Some(e) if !e.long.is_empty() => {
                if e.long.chars().count() > 14 {
                    e.long.chars().take(13).collect::<String>() + "…"
                } else {
                    e.long.clone()
                }
            }
            _ => String::new(),
        }
    }

    fn is_contact_op(op: &str) -> bool {
        matches!(
            op,
            "STR" | "STR-NOT" | "AND" | "AND-NOT" | "OR" | "OR-NOT" | "AND-STR" | "OR-STR"
        )
    }

    /// Номер инструкции, которой соответствует графический элемент.
    fn instruction_of(app: &App, prim_index: usize) -> Option<usize> {
        let rung = app.rung()?;
        let prims = layout_rung(rung).prims;
        let prim = prims.get(prim_index)?;
        match prim {
            Prim::Contact { .. } => {
                let k = prims[..prim_index]
                    .iter()
                    .filter(|p| matches!(p, Prim::Contact { .. }))
                    .count();
                rung.instrs
                    .iter()
                    .enumerate()
                    .filter(|(_, i)| is_contact_op(&i.op))
                    .nth(k)
                    .map(|(i, _)| i)
            }
            Prim::Coil { .. } => rung
                .instrs
                .iter()
                .rposition(|i| matches!(i.op.as_str(), "OUT" | "OUT-NOT" | "SET" | "RST")),
            Prim::Box { op, .. } => rung
                .instrs
                .iter()
                .rposition(|i| i.op.eq_ignore_ascii_case(op)),
            _ => None,
        }
    }

    fn selected_address(app:&App)->Option<String>{
        let prim=layout_rung(app.rung()?).prims.get(app.sel_prim?)?.clone();
        let raw=match prim{
            Prim::Contact{label,..}|Prim::Coil{label,..}=>label,
            Prim::Box{args,..}=>args.get(app.sel_param?)?.clone(),
            _=>return None,
        };
        if cioprg_ladder::signals::classify(&raw)==cioprg_ladder::signals::Kind::Constant{return None;}
        Some(raw)
    }
    enum NoteTarget{Network(usize,usize),Signal(String)}
    fn network_binding(app:&App,sec:usize,idx:usize)->Option<String>{
        let section=app.program.as_ref()?.sections.get(sec)?;
        let rung=section.rungs.iter().find(|r|r.index==idx)?;
        Some(format!("{}\n{}\n{}",section.title,rung.line,rung.text()))
    }
    fn bound_note(app:&App,sec:usize,idx:usize)->Option<&str>{
        let binding=network_binding(app,sec,idx)?;
        app.notes.network_for(sec,idx,&binding)
    }
    fn stored_note<'a>(app:&'a App,target:&NoteTarget)->Option<&'a str>{
        match target{NoteTarget::Network(s,i)=>app.notes.network(*s,*i),NoteTarget::Signal(a)=>app.notes.signal(a)}
    }
    fn confirm(hwnd:Hwnd,text:&str)->bool{
        unsafe{MessageBoxW(hwnd,wide(text).as_ptr(),wide("cioprg-ladder").as_ptr(),0x34|0x100)==6}
    }
    unsafe fn edit_note(app:&mut App,target:NoteTarget,delete:bool){
        if app.notes_read_error{message(app.hwnd,"Запись комментариев отключена: исправьте файл и перечитайте CIOPRG.LST.",true);return;}
        let old=stored_note(app,&target).unwrap_or("").to_string();
        let (title,binding)=match &target{
            NoteTarget::Network(s,i)=>{
                let Some(binding)=network_binding(app,*s,*i) else{return};
                if !old.is_empty()&&bound_note(app,*s,*i).is_none()&&!confirm(app.hwnd,"Старая привязка не подтверждена. Продолжить работу с этим комментарием для текущей сети?"){return;}
                let title=app.program.as_ref().and_then(|p|p.sections.get(*s)).map(|s|s.title.as_str()).unwrap_or("");
                (format!("Комментарий — {title}, строка {i}"),Some(binding))
            }
            NoteTarget::Signal(a)=>(format!("Комментарий — сигнал {a}"),None),
        };
        let text=if delete{String::new()}else{let Some(t)=prompt_text(app.hwnd,&title,&old) else{return};t};
        if text.trim().is_empty()&&(old.is_empty()||!confirm(app.hwnd,&format!("{title}\nУдалить комментарий?"))){return;}
        let mut next=app.notes.clone();
        match target{
            NoteTarget::Network(s,i)=>next.set_bound_network(s,i,binding.as_deref().unwrap_or(""),&text),
            NoteTarget::Signal(a)=>next.set_signal(&a,&text),
        }
        match next.save(&app.notes_path){
            Ok(())=>{app.notes=next;refresh_list(app);InvalidateRect(app.hwnd,null(),1);}
            Err(e)=>message(app.hwnd,&format!("Комментарий не сохранён. Предыдущие данные оставлены без изменений.\n{e}"),true),
        }
    }
    unsafe fn copy_address(hwnd:Hwnd,addr:&str){
        let data=wide(addr);
        let mem=GlobalAlloc(2,data.len()*std::mem::size_of::<u16>());
        if mem.is_null(){message(hwnd,"Не удалось выделить буфер обмена.",true);return;}
        let ptr=GlobalLock(mem) as *mut u16;
        if ptr.is_null(){GlobalFree(mem);message(hwnd,"Не удалось открыть буфер обмена.",true);return;}
        std::ptr::copy_nonoverlapping(data.as_ptr(),ptr,data.len());
        GlobalUnlock(mem);
        let mut transferred=false;
        if OpenClipboard(hwnd)!=0{
            if EmptyClipboard()!=0{transferred=!SetClipboardData(13,mem).is_null();}
            CloseClipboard();
        }
        if !transferred{GlobalFree(mem);message(hwnd,"Не удалось скопировать адрес.",true);}
    }
    unsafe fn context_menu(hwnd:Hwnd,app:&mut App,source:Hwnd,pos:Point){
        if pos.x == -1 && pos.y == -1{return;}
        let mut client=Rect::default();GetClientRect(hwnd,&mut client);
        let mut p=Point{x:pos.x,y:pos.y};ScreenToClient(hwnd,&mut p);
        let bottom=client.bottom-app.bottom_h;
        let ladder=Rect::new(app.left_w,TOOLBAR_H,client.right-app.right_w,bottom);
        let mut target=None;
        if source==app.list{
            let mut q=Point{x:pos.x,y:pos.y};ScreenToClient(app.list,&mut q);
            let packed=((q.y as u16 as usize)<<16)|q.x as u16 as usize;
            let result=SendMessageW(app.list,0x01A9,0,packed as isize) as usize;
            if result>>16==0{
                let row=result&0xffff;let mut rect=Rect::default();
                if SendMessageW(app.list,0x0198,row,(&mut rect as *mut Rect) as isize)!=-1&&rect.contains(q.x,q.y){
                    if let Some(Some(entry))=app.list_map.get(row).copied(){
                        select_entry(app,entry);
                        if let Some((s,i))=app.current(){target=Some(NoteTarget::Network(s,i));}
                    }
                }
            }
        }else if source==hwnd&&ladder.contains(p.x,p.y){
            let hit=ladder_hit(hwnd,app,ladder_content(ladder),p.x,p.y);
            app.sel_prim=hit.map(|h|h.0);app.sel_param=hit.and_then(|h|h.1);
            if let Some(a)=selected_address(app){target=Some(NoteTarget::Signal(a));}
            else if let Some((s,i))=app.current(){target=Some(NoteTarget::Network(s,i));}
            InvalidateRect(hwnd,null(),1);
        }else if source==hwnd&&app.tab==Tab::Signals&&p.x>=8&&p.x<client.right-app.right_w&&p.y>=bottom+52&&p.y+16<=client.bottom{
            let row=((p.y-bottom-52)/18) as usize+app.sig_scroll.max(0) as usize;
            if let Some(r)=signal_rows(app).get(row){target=Some(NoteTarget::Signal(r.addr.clone()));}
        }
        let Some(target)=target else{return};
        let has=stored_note(app,&target).is_some();
        let menu=CreatePopupMenu();if menu.is_null(){return;}
        let disabled=if app.notes_read_error{1}else{0};
        AppendMenuW(menu,MF_STRING|disabled|if has{1}else{0},1,wide("Добавить комментарий").as_ptr());
        AppendMenuW(menu,MF_STRING|disabled|if has{0}else{1},2,wide("Редактировать комментарий").as_ptr());
        AppendMenuW(menu,MF_STRING|disabled|if has{0}else{1},3,wide("Удалить комментарий").as_ptr());
        if matches!(&target,NoteTarget::Signal(_)){
            AppendMenuW(menu,MF_SEPARATOR,0,null());
            AppendMenuW(menu,MF_STRING,4,wide("Найти использования").as_ptr());
            AppendMenuW(menu,MF_STRING,6,wide("Найти чтения").as_ptr());
            AppendMenuW(menu,MF_STRING,7,wide("Найти записи").as_ptr());
            AppendMenuW(menu,MF_STRING,5,wide("Копировать адрес").as_ptr());
        }
        let cmd=TrackPopupMenu(menu,0x0100|0x0080|0x0002,pos.x,pos.y,0,hwnd,null());
        DestroyMenu(menu);
        match cmd{
            1|2=>edit_note(app,target,false),
            3=>edit_note(app,target,true),
            4|6|7=>if let NoteTarget::Signal(a)=target{let prefix=match cmd{6=>"read:",7=>"write:",_=>"addr:"};SetWindowTextW(app.edit,wide(&format!("{prefix}{a}")).as_ptr());run_search(app);},
            5=>if let NoteTarget::Signal(a)=target{copy_address(hwnd,&a);},
            _=>{}
        }
    }

    fn pick_names(hwnd: Hwnd) -> Option<PathBuf> {
        let filter: Vec<u16> = "Файлы имён (*.dat;*.nam)\0*.dat;*.nam\0Все файлы (*.*)\0*.*\0\0"
            .encode_utf16()
            .collect();
        let title = wide("Выберите файл имён (IONAME.DAT, IOMNAME.DAT или .nam)");
        let mut buffer = [0u16; 2048];
        let mut ofn = OpenFileNameW {
            l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
            hwnd_owner: hwnd,
            h_instance: null_mut(),
            lpstr_filter: filter.as_ptr(),
            lpstr_custom_filter: null_mut(),
            n_max_cust_filter: 0,
            n_filter_index: 1,
            lpstr_file: buffer.as_mut_ptr(),
            n_max_file: buffer.len() as u32,
            lpstr_file_title: null_mut(),
            n_max_file_title: 0,
            lpstr_initial_dir: null(),
            lpstr_title: title.as_ptr(),
            flags: 0x0000_1000 | 0x0000_0800 | 0x0008_0000 | 0x0000_0008,
            n_file_offset: 0,
            n_file_extension: 0,
            lpstr_def_ext: null(),
            l_cust_data: 0,
            lpfn_hook: null_mut(),
            lpstr_template_name: null(),
            pv_reserved: null_mut(),
            dw_reserved: 0,
            flags_ex: 0,
        };
        let ok = unsafe { GetOpenFileNameW(&mut ofn) };
        if ok == 0 {
            return None;
        }
        let end = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
        let path = String::from_utf16_lossy(&buffer[..end]);
        if path.is_empty() { None } else { Some(PathBuf::from(path)) }
    }

    fn csv_field(value: &str) -> String {
        if value.contains(|c: char| matches!(c, ';' | '"' | '\n' | '\r')) {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value.to_string()
        }
    }

    fn export_csv(app: &App) {
        let Some(file) = &app.file else {
            message(app.hwnd, "Сначала откройте файл CIO.", true);
            return;
        };
        let mut path = file.clone();
        path.set_extension("signals.csv");
        let rows = signal_rows(app);
        let mut text = String::from("\u{feff}"); // BOM, чтобы Excel понял UTF-8
        text.push_str("Address;Type;Short Name;Long Name;Comment;Reads;Writes;Total Uses;Lines\n");
        for r in &rows {
            let addr = r.addr.trim_start_matches('#');
            let short = app.names.short(addr).unwrap_or("");
            let long = app.names.long(addr).unwrap_or("");
            let comment = app.notes.signal(addr).unwrap_or("");
            let total = r.reads + r.writes;
            text.push_str(&format!(
                "{};{};{};{};{};{};{};{};{}\n",
                csv_field(&r.addr),
                csv_field(r.kind),
                csv_field(short),
                csv_field(long),
                csv_field(comment),
                r.reads,
                r.writes,
                total,
                csv_field(&r.rows)
            ));
        }
        match super::write_signals_csv(&path, &text) {
            Ok(()) => message(
                app.hwnd,
                &format!(
                    "Экспортировано {} сигналов (с учётом фильтра и сортировки):\n{}",
                    rows.len(),
                    path.display()
                ),
                false,
            ),
            Err(e) => message(app.hwnd, &format!("Не удалось создать CSV (существующий файл не перезаписывается):\n{}\n{}", path.display(), e), true),
        }
    }

    fn tab_rects(area: Rect) -> [(Rect, Tab); 4] {
        [
            (Rect::new(area.left + 8, area.top + 4, area.left + 124, area.top + 28), Tab::Mnemonics),
            (Rect::new(area.left + 126, area.top + 4, area.left + 236, area.top + 28), Tab::Signals),
            (Rect::new(area.left + 238, area.top + 4, area.left + 330, area.top + 28), Tab::Search),
            (Rect::new(area.left + 332, area.top + 4, area.left + 470, area.top + 28), Tab::Messages),
        ]
    }

    unsafe fn draw_bottom(g: &Gfx, app: &App, area: Rect) {
        g.fill(area, colors().panel);
        g.frame(area, colors().line);
        for (r, tab) in tab_rects(area) {
            let active = app.tab == tab;
            g.fill(r,if active{colors().panel}else{colors().header});
            if active {g.fill(Rect::new(r.left,r.bottom-3,r.right,r.bottom),colors().accent);}
            let name = match tab {
                Tab::Mnemonics => "Мнемоники",
                Tab::Signals => "Сигналы",
                Tab::Search => "Поиск",
                Tab::Messages => "Alarm / Message",
            };
            g.text(r.left + 8, r.top + 5, name, if active { colors().accent } else { colors().dim }, active);
        }
        let content = Rect::new(area.left + 8, area.top + 32, area.right - 8, area.bottom - 4);
        match app.tab {
            Tab::Mnemonics => draw_rung_mnemonics(g, app, content),
            Tab::Signals => draw_signals(g, app, content),
            Tab::Search => draw_hits(g, app, content),
            Tab::Messages => draw_messages(g, app, content),
        }
    }

    unsafe fn draw_signals(g: &Gfx, app: &App, area: Rect) {
        let rows = signal_rows(app);
        let head = "Адрес          Тип        Имя            Комментарий                       Чт  Зап  Строки";
        g.text(area.left, area.top, head, colors().dim, true);
        let mut y = area.top + 20;
        let max_rows = ((area.bottom - y) / 18).max(1) as usize;
        let start = (app.sig_scroll.max(0) as usize).min(rows.len());
        for r in rows.iter().skip(start).take(max_rows) {
            if y + 16 > area.bottom {
                break;
            }
            g.text(area.left, y, &format!("{:<14}", r.addr), colors().text, false);
            g.text(area.left + 118, y, &format!("{:<8}", r.kind), colors().dim, false);
            g.text(area.left + 186, y, &format!("{:<14}", r.name), colors().accent, false);
            let comment: String = r.comment.chars().take(30).collect();
            g.text(area.left + 300, y, &comment, colors().dim, false);
            g.text(area.left + 540, y, &format!("{:>3}", r.reads), colors().text, false);
            g.text(area.left + 576, y, &format!("{:>3}", r.writes), colors().text, false);
            g.text(area.left + 616, y, &r.rows, colors().dim, false);
            y += 18;
        }
        let info = format!(
            "{} сигналов · сортировка: {} · фильтр: {} · «Файл → Экспорт сигналов в CSV»",
            rows.len(),
            match app.sort {
                SortMode::Address => "адрес",
                SortMode::Reads => "чтения",
                SortMode::Writes => "записи",
                SortMode::Uses => "использования",
            },
            match app.filter {
                KindFilter::All => "все",
                KindFilter::Bit => "биты",
                KindFilter::Register => "регистры",
                KindFilter::Word => "слова",
            }
        );
        g.text(area.right - g.text_w(&info) - 4, area.bottom - 16, &info, colors().dim, false);
    }

    unsafe fn draw_messages(g: &Gfx, app: &App, area: Rect) {
        let Some(program) = &app.program else {
            g.text(area.left, area.top, "Файл не открыт", colors().dim, false);
            return;
        };
        let mut y = area.top;
        let mut any = false;
        for sec in &program.sections {
            if !matches!(
                sec.kind,
                cioprg_ladder::model::SectionKind::Alarm
                    | cioprg_ladder::model::SectionKind::Message
            ) {
                continue;
            }
            if sec.messages.is_empty() {
                continue;
            }
            any = true;
            if y + 16 > area.bottom {
                break;
            }
            g.text(area.left, y, &format!("{}:", sec.title), colors().accent, true);
            y += 17;
            for line in &sec.messages {
                if y + 16 > area.bottom {
                    break;
                }
                g.text(area.left + 16, y, line, colors().text, false);
                y += 16;
            }
            y += 4;
        }
        if !any {
            g.text(
                area.left,
                area.top,
                "Секции ALARM/MESSAGE пусты (или отсутствуют в этом файле).",
                colors().dim,
                false,
            );
        }
    }

    unsafe fn draw_hits(g: &Gfx, app: &App, area: Rect) {
        let label=format!("{} совпадений · addr: / read: / write: / op: / text:",app.hits.len());
        g.text(area.left,area.top,&label,colors().dim,true);
        if app.hits.is_empty() {g.text(area.left,area.top+20,"Введите запрос и нажмите Enter.",colors().dim,false);return;}
        let mut y=area.top+20;
        let skip=app.hits_scroll.max(0) as usize;
        for (i,hit) in app.hits.iter().enumerate().skip(skip) {
            if y+16>area.bottom{break;}
            let active=app.hit_pos==Some(i);
            let section=app.program.as_ref().and_then(|p|p.sections.get(hit.section)).map(|s|s.title.as_str()).unwrap_or("?");
            let text=format!("{} / {}   стр. {}   {}   {}",section,hit.rung_index,hit.line,hit.kind.ru(),hit.what);
            if active{g.fill(Rect::new(area.left,y,area.right,y+17),colors().selection);}
            g.text(area.left,y,&text,if active{colors().accent}else{colors().text},active);
            y+=18;
        }
    }

    /// Клик по нижним вкладкам, таблице сигналов и переключателю языка.
    unsafe fn handle_panel_click(hwnd: Hwnd, app: &mut App, x: i32, y: i32, client: Rect) -> bool {
        let bottom_top = client.bottom - app.bottom_h;
        let area = Rect::new(0, bottom_top, client.right - app.right_w, client.bottom);
        if area.contains(x, y) {
            for (r, tab) in tab_rects(area) {
                if r.contains(x, y) {
                    app.tab = tab;
                    InvalidateRect(hwnd, null(), 1);
                    return true;
                }
            }
            let content_top = area.top + 32;
            match app.tab {
                Tab::Signals if y >= content_top + 20 => {
                    let row = ((y - (content_top + 20)) / 18) as usize
                        + app.sig_scroll.max(0) as usize;
                    {
                        let rows = signal_rows(app);
                        if let Some(r) = rows.get(row) {
                            let addr = r.addr.trim_start_matches('#').to_string();
                            if let Some(sig) = app.index.as_ref().and_then(|i| i.get(&addr)) {
                                if let Some(first) = sig.uses.first() {
                                    let rung = first.rung;
                                    jump_to_rung(app, rung);
                                }
                            }
                        }
                        return true;
                    }
                }
                Tab::Search if y >= content_top+20 && y+16<=area.bottom-4 => {
                    let row=((y-content_top-20)/18) as usize+app.hits_scroll.max(0) as usize;
                    select_hit(app,row);
                    return true;
                }
                _ => {}
            }
            return true;
        }

        false
    }


    unsafe fn draw_rung_mnemonics(g: &Gfx, app: &App, area: Rect) {
        let Some(rung) = app.rung() else {
            g.text(area.left, area.top, "Файл не открыт", colors().dim, false);
            return;
        };
        // мнемоника, относящаяся к выбранному на схеме элементу
        let active = app.sel_prim.and_then(|i| instruction_of(app, i)).and_then(|i|rung.instrs.get(i)).map(|i|i.line).or(app.source_line);
        let mut y = area.top;
        let skip = app.mn_scroll.max(0) as usize;
        for instr in source_rows(rung).into_iter().skip(skip) {
            if y + 16 > area.bottom {
                break;
            }
            let on = active == Some(instr.line);
            if on {
                g.fill(Rect::new(area.left - 4, y - 2, area.right, y + 15), colors().selection);
            }
            g.text(
                area.left,
                y,
                &format!("{:>5}  {}", instr.line, instr.raw),
                if on { colors().accent } else { colors().text },
                on,
            );
            y += 17;
        }
    }

    unsafe fn draw_info_new(g: &Gfx, app: &App, area: Rect) {
        g.fill(area, colors().panel);
        g.frame(area, colors().line);
        let area = Rect::new(
            area.left,
            area.top - app.info_scroll,
            area.right,
            area.bottom - app.info_scroll,
        );
        let x = area.left + 12;
        let w = area.w() - 24;
        let mut y = area.top + 10;

        let Some(program) = &app.program else {
            g.text(x, y, "Файл не открыт", colors().text, true);
            return;
        };
        let Some((sec, idx)) = app.current() else { return };
        let Some(rung) = program
            .sections
            .get(sec)
            .and_then(|s| s.rungs.iter().find(|r| r.index == idx))
        else {
            return;
        };

        let prim = app
            .sel_prim
            .and_then(|i| layout_rung(rung).prims.get(i).cloned());

        match prim {
            Some(Prim::Contact { label, negated, .. }) => {
                g.text(x, y, "КОНТАКТ / CONTACT", colors().dim, true);
                y += 20;
                g.text(x, y, &format!("{} {}", if negated { "НЗ / NC" } else { "НО / NO" }, label), colors().text, true);
                y += 24;
                y = draw_paragraph(g, x, y, w, &wrap(&contact_info(app, &label, negated), 44), colors().text);
                if let Some(note) = app.notes.signal(label.trim_start_matches('#')) {
                    y += 2;
                    y = draw_paragraph(g, x, y, w, &wrap(&format!("Комментарий: {}", note), 44), colors().accent);
                } else if let Some(long) = app.names.long(label.trim_start_matches('#')) {
                    y += 2;
                    y = draw_paragraph(g, x, y, w, &wrap(&format!("Имя: {}", long), 44), colors().dim);
                }
                y += 8;
                draw_xref(g, app, &label, x, y, w);
            }
            Some(Prim::Coil { label, negated, .. }) => {
                g.text(x, y, "КАТУШКА / COIL", colors().dim, true);
                y += 20;
                g.text(x, y, &format!("{} {}", if negated { "OUT-NOT" } else { "OUT" }, label), colors().text, true);
                y += 24;
                y = draw_paragraph(g, x, y, w, &wrap(&coil_info(app, &label), 44), colors().text);
                if let Some(note) = app.notes.signal(label.trim_start_matches('#')) {
                    y += 2;
                    y = draw_paragraph(g, x, y, w, &wrap(&format!("Комментарий: {}", note), 44), colors().accent);
                } else if let Some(long) = app.names.long(label.trim_start_matches('#')) {
                    y += 2;
                    y = draw_paragraph(g, x, y, w, &wrap(&format!("Имя: {}", long), 44), colors().dim);
                }
                y += 8;
                draw_xref(g, app, &label, x, y, w);
            }
            Some(Prim::Box { op, title, detail, extra, .. }) => {
                g.text(x, y, "БЛОК / BLOCK", colors().dim, true);
                y += 20;
                let head = format!("{}  {}  {}", title, detail, extra);
                g.text(x, y, head.trim(), colors().text, true);
                y += 22;
                match instr::info(&op) {
                    Some(info) => {
                        let head = format!("{} · {}", info.category.ru(), info.format);
                        y = draw_paragraph(g, x, y, w, &wrap(&head, 44), colors().dim);
                        y += 4;
                        y = draw_paragraph(g, x, y, w, &wrap(info.title_l(app.lang), 44), colors().text);
                        y = draw_paragraph(g, x, y, w, &wrap(info.func_l(app.lang), 44), colors().text);
                        y += 8;
                        g.text(x, y, "Параметры / Parameters:", colors().dim, true);
                        y += 18;
                        for p in info.params {
                            let role = match p.role {
                                Role::Read => "чтение / read",
                                Role::Write => "запись / write",
                                Role::ReadWrite => "чтение-запись / rw",
                            };
                            y = draw_paragraph(
                                g,
                                x,
                                y,
                                w,
                                &wrap(&format!("• {} — {} ({})", p.name, role, p.types), 44),
                                colors().text,
                            );
                        }
                        y += 4;
                        y = draw_paragraph(g, x, y, w, &wrap(info.source, 44), colors().dim);
                    }
                    None => {
                        y = draw_paragraph(
                            g,
                            x,
                            y,
                            w,
                            &wrap("Описание инструкции отсутствует в базе / not in the reference database", 44),
                            colors().text,
                        );
                    }
                }

                // выбранный параметр блока и его Cross Reference
                if let Some(prim_sel) = app.sel_prim {
                    if let Some(Prim::Box { args, writes, .. }) =
                        layout_rung(rung).prims.get(prim_sel)
                    {
                        if let Some(p) = app.sel_param {
                            if let Some(value) = args.get(p) {
                                let role = if *writes.get(p).unwrap_or(&false) {
                                    "запись / write"
                                } else {
                                    "чтение / read"
                                };
                                let name = instr::info(&op)
                                    .and_then(|i| i.params.get(p))
                                    .map(|i| i.name)
                                    .unwrap_or("параметр");
                                y += 6;
                                g.text(x, y, "ВЫБРАННЫЙ ПАРАМЕТР", colors().dim, true);
                                y += 18;
                                y = draw_paragraph(
                                    g,
                                    x,
                                    y,
                                    w,
                                    &wrap(&format!("{} = {} ({})", name, value, role), 44),
                                    colors().accent,
                                );
                                if let Some(note)=app.notes.signal(value){
                                    y=draw_paragraph(g,x,y+4,w,&wrap(&format!("Комментарий: {}",note),44),colors().accent);
                                }
                                if cioprg_ladder::signals::classify(value)!=cioprg_ladder::signals::Kind::Constant {
                                    y += 4; draw_xref(g,app,value,x,y,w);
                                }
                            }
                        }
                    }
                }
            }
            _ => {
                g.text(x, y, "СТРОКА / LINE", colors().dim, true);
                y += 20;
                let title = format!("{} · строка {}", program.sections[sec].title, idx);
                g.text(x, y, &title, colors().text, true);
                y += 22;
                let text = format!(
                    "Строка .LST: {}\nИнструкций: {}\nВыход: {}",
                    rung.line,
                    rung.instrs.len(),
                    rung.out.op()
                );
                y = draw_paragraph(g, x, y, w, &wrap(&text, 44), colors().text);
                if let Some(note) = bound_note(app, sec, idx) {
                    y += 4;
                    y = draw_paragraph(g, x, y, w, &wrap(&format!("Комментарий: {}", note), 44), colors().accent);
                } else if app.notes.network(sec,idx).is_some(){
                    y=draw_paragraph(g,x,y,w,&wrap("Комментарий требует подтверждения привязки [?]",44),colors().dim);
                }
                y += 6;
                if let Some(addr) = match &rung.out {
                    Out::Coil { bit, .. } => Some(bit.addr.clone()),
                    Out::Func { args, .. } => args.last().cloned(),
                } {
                    draw_xref(g, app, &addr, x, y, w);
                }
            }
        }

        if !app.hits.is_empty() {
            let s = format!("Поиск: {} совпадений", app.hits.len());
            g.text(x, area.bottom - 54, &s, colors().accent, true);
        }
    }

    /// Блок cross-reference: где формируется и где используется сигнал.
    unsafe fn draw_xref(g: &Gfx, app: &App, addr: &str, x: i32, mut y: i32, w: i32) {
        let Some(index) = &app.index else { return };
        let clean = addr.trim_start_matches('#');
        let Some(sig) = index.get(clean) else { return };

        let formulas: Vec<String> = sig
            .uses
            .iter()
            .filter(|u| matches!(u.role, Role::Write | Role::ReadWrite))
            .map(|u| format!("сеть {}, стр. {} ({})", u.rung, u.line, u.op))
            .collect();
        let usages: Vec<String> = sig
            .uses
            .iter()
            .filter(|u| matches!(u.role, Role::Read | Role::ReadWrite))
            .map(|u| format!("сеть {}, стр. {} ({})", u.rung, u.line, u.op))
            .collect();

        g.text(x, y, "CROSS REFERENCE", colors().dim, true);
        y += 18;
        let f = if formulas.is_empty() {
            "формируется: —".to_string()
        } else {
            format!("формируется: {}", formulas.join(", "))
        };
        y = draw_paragraph(g, x, y, w, &wrap(&f, 44), colors().text);
        let u = if usages.is_empty() {
            "используется: —".to_string()
        } else {
            let mut list = usages.clone();
            if list.len() > 14 {
                list.truncate(14);
                list.push("…".into());
            }
            format!("используется: {}", list.join(", "))
        };
        y = draw_paragraph(g, x, y, w, &wrap(&u, 44), colors().text);
        g.text(x, y + 4, &format!("всего: чтений {}, записей {}", sig.reads(), sig.writes()), colors().dim, false);
    }


    // -------------------------------------------------- комментарии

    struct DlgState {
        edit: Hwnd,
        done: bool,
        text: String,
    }

    thread_local! { static DLG_REGISTERED: Cell<bool> = const { Cell::new(false) }; }

    unsafe extern "system" fn dlg_proc(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize {
        if let Some(result)=appearance_message(hwnd,msg,wparam,lparam){return result;}
        dispatch(hwnd, msg, wparam, lparam, dialog_message)
    }

    unsafe fn dialog_message(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize, state: &mut DlgState) -> isize {
        match msg {
            WM_CREATE => {
                let instance = GetModuleHandleW(null());
                let edit = CreateWindowExW(
                    0,
                    wide("EDIT").as_ptr(),
                    wide("").as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | WS_VSCROLL | ES_LEFT | 0x0004 | 0x0040 | 0x1000,
                    12,12,514,180,
                    hwnd,
                    ID_DLG_EDIT as usize as *mut c_void,
                    instance,
                    null_mut(),
                );
                let _ok = CreateWindowExW(
                    0,
                    wide("BUTTON").as_ptr(),
                    wide("Сохранить").as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW,
                    322,204,100,28,
                    hwnd,
                    ID_DLG_OK as usize as *mut c_void,
                    instance,
                    null_mut(),
                );
                let _cancel = CreateWindowExW(
                    0,
                    wide("BUTTON").as_ptr(),
                    wide("Отмена").as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW,
                    430,204,96,28,
                    hwnd,
                    ID_DLG_CANCEL as usize as *mut c_void,
                    instance,
                    null_mut(),
                );
                let clear=CreateWindowExW(0,wide("BUTTON").as_ptr(),wide("Очистить").as_ptr(),
                    WS_CHILD|WS_VISIBLE|WS_TABSTOP|BS_OWNERDRAW,12,204,96,28,hwnd,ID_DLG_CLEAR as usize as *mut c_void,instance,null_mut());
                if edit.is_null() || _ok.is_null() || _cancel.is_null() || clear.is_null() { return -1; }
                for control in [_ok,_cancel,clear]{SendMessageW(control,0x0030,GetStockObject(17) as usize,1);}
                state.edit = edit;
                let mut buffer=wide(&state.text.replace("\r\n","\n").replace('\n',"\r\n"));
                SetWindowTextW(edit, buffer.as_mut_ptr());
                let font = GetStockObject(17); // системный, не принадлежит окну
                SendMessageW(edit, 0x0030, font as usize, 1);
                SetFocus(edit);
                0
            }
            WM_COMMAND => {
                let id = wparam & 0xffff;
                if id == ID_DLG_OK as usize {
                    let mut buffer=vec![0u16;GetWindowTextLengthW(state.edit).max(0) as usize+1];
                    let len=GetWindowTextW(state.edit,buffer.as_mut_ptr(),buffer.len() as i32);
                    state.text=String::from_utf16_lossy(&buffer[..len.max(0) as usize]);
                    state.done = true;
                    DestroyWindow(hwnd);
                } else if id == ID_DLG_CLEAR as usize {
                    SetWindowTextW(state.edit,wide("").as_ptr());SetFocus(state.edit);
                } else if id == ID_DLG_CANCEL as usize {
                    state.done = false;
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_CLOSE => {
                DestroyWindow(hwnd);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe fn prompt_text(owner: Hwnd, title: &str, initial: &str) -> Option<String> {
        let instance = GetModuleHandleW(null());
        if !DLG_REGISTERED.with(Cell::get) {
            let class = wide("CioprgNoteDlg");
            let wc = WndClassExW {
                cb_size: std::mem::size_of::<WndClassExW>() as u32,
                style: 0,
                wnd_proc: Some(dlg_proc),
                cls_extra: 0,
                wnd_extra: 0,
                instance,
                icon: null_mut(),
                cursor: LoadCursorW(null_mut(), 32512usize as *const u16),
                background: null_mut(),
                menu_name: null(),
                class_name: class.as_ptr(),
                icon_small: null_mut(),
            };
            if RegisterClassExW(&wc) == 0 && GetLastError() != 1410 {
                message(owner, "Не удалось зарегистрировать окно комментария", true);
                return None;
            }
            DLG_REGISTERED.with(|flag| flag.set(true));
        }
        let state = WindowState::new(DlgState {
            edit: null_mut(),
            done: false,
            text: initial.to_string(),
        }, false);
        let dlg = CreateWindowExW(
            0x0000_0001, // WS_EX_DLGMODALFRAME
            wide("CioprgNoteDlg").as_ptr(),
            wide(title).as_ptr(),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            552,
            282,
            owner,
            null_mut(),
            instance,
            Rc::as_ptr(&state) as *mut c_void,
        );
        if dlg.is_null() {
            message(owner, "Не удалось открыть окно комментария", true);
            return None;
        }
        refresh_appearance(dlg);
        EnableWindow(owner, 0);
        let mut msg: Msg = std::mem::zeroed();
        while IsWindow(dlg) != 0 {
            let result = GetMessageW(&mut msg, null_mut(), 0, 0);
            if result == 0 {
                DestroyWindow(dlg);
                PostQuitMessage(msg.w_param as i32);
                break;
            }
            if result == -1 {
                let code = GetLastError();
                DestroyWindow(dlg);
                message(owner, &format!("GetMessageW: ошибка Win32 {}", code), true);
                break;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        EnableWindow(owner, 1);
        SetFocus(owner);
        let state = state.data.borrow();
        if state.done { Some(state.text.clone()) } else { None }
    }


    // ------------------------------------------------- библиотека инструкций

    const LIB_CLASS: &str = "CioprgInstrLibrary";

    struct LibState {
        hwnd: Hwnd,
        list: Hwnd,
        edit: Hwnd,
        lang: Lang,
        filter: String,
        items: Vec<usize>,
        sel: usize,
    }

    thread_local! { static LIB_WINDOW: Cell<Hwnd> = const { Cell::new(null_mut()) }; }

    unsafe fn lib_rebuild(state: &mut LibState) {
        let needle = state.filter.to_lowercase();
        state.items.clear();
        for (i, info) in instr::all().iter().enumerate() {
            let hay = format!("{} {} {} {}", info.op, info.title, info.title_en, info.func).to_lowercase();
            if needle.is_empty() || hay.contains(&needle) {
                state.items.push(i);
            }
        }
        SendMessageW(state.list, 0x0184, 0, 0);
        for idx in &state.items {
            let info = &instr::all()[*idx];
            let text = format!("{:<8} {}", info.op, info.title_l(state.lang));
            let w = wide(&text);
            SendMessageW(state.list, 0x0180, 0, w.as_ptr() as isize);
        }
        if !state.items.is_empty() {
            if state.sel >= state.items.len() {
                state.sel = 0;
            }
            SendMessageW(state.list, 0x0186, state.sel, 0);
        }
        InvalidateRect(state.hwnd, null(), 1);
    }


    /// Короткое имя параметра: "D (Curr Value)" -> "D".
    fn short_param(name: &str) -> &str {
        name.split(|c: char| c == ' ' || c == '(')
            .next()
            .unwrap_or(name)
    }

    /// Пиктограмма инструкции — как в столбце Symbol руководства.
    unsafe fn draw_symbol(g: &Gfx, info: &instr::InstrInfo, area: Rect) {
        let cy = area.top + area.h() / 2;
        let left = area.left + 10;
        let right = area.right - 10;
        match info.category {
            instr::Category::Contact => {
                let l = area.left + area.w() / 2 - 46;
                let r = l + 24;
                g.line(left, cy, l, cy, 1, colors().wire);
                g.line(l, cy - 12, l, cy + 12, 2, colors().wire);
                g.line(r, cy - 12, r, cy + 12, 2, colors().wire);
                g.line(r, cy, right, cy, 1, colors().wire);
                if info.op.ends_with("-NOT") {
                    g.line(l, cy + 12, r, cy - 12, 2, colors().nc);
                }
                g.text_center((l + r) / 2, cy - 30, info.op, colors().dim);
            }
            instr::Category::Coil => {
                let l = area.left + area.w() / 2 - 30;
                let r = l + 22;
                g.line(left, cy, l, cy, 1, colors().wire);
                g.line(l, cy - 13, l - 9, cy, 2, colors().block);
                g.line(l - 9, cy, l, cy + 13, 2, colors().block);
                g.line(r, cy - 13, r + 9, cy, 2, colors().block);
                g.line(r + 9, cy, r, cy + 13, 2, colors().block);
                g.line(r, cy, right, cy, 1, colors().wire);
                g.text_center((l + r) / 2, cy - 30, info.op, colors().dim);
            }
            _ => {
                // блок: вход сверху, мнемоника в середине, выход снизу
                let w = 150;
                let bx = Rect::new(area.left + area.w() / 2 - w / 2, cy - 34, area.left + area.w() / 2 + w / 2, cy + 34);
                g.line(left, cy, bx.left, cy, 1, colors().wire);
                g.line(bx.right, cy, right, cy, 1, colors().wire);
                g.round_rect(bx, colors().panel, colors().block, 4);
                let first = info.params.first().map(|p| short_param(p.name)).unwrap_or("");
                let last = info.params.last().map(|p| short_param(p.name)).unwrap_or("");
                if !first.is_empty() {
                    g.text_center((bx.left + bx.right) / 2, bx.top + 8, first, colors().text);
                }
                g.text_center((bx.left + bx.right) / 2, cy - 7, info.op, colors().block);
                if !last.is_empty() && last != first {
                    g.text_center((bx.left + bx.right) / 2, bx.bottom - 20, last, colors().text);
                }
            }
        }
    }

    unsafe fn lib_paint(hwnd: Hwnd, state: &LibState) {
        let Some(paint) = PaintSession::begin(hwnd) else { return; };
        let hdc = paint.hdc;
        let mut client = Rect::default();
        GetClientRect(hwnd, &mut client);
        let g = Gfx::new(hdc, 1.0);
        g.fill(client, colors().bg);

        let left = 396;
        let detail = Rect::new(left, 0, client.right, client.bottom);
        g.fill(detail, colors().panel);
        g.line(left, 0, left, client.bottom, 1, colors().line);

        let x = detail.left + 14;
        let w = detail.w() - 28;
        let mut y = 14;
        let sym_area = Rect::new(x, y, x + 260, y + 96);
        // пиктограмма инструкции (столбец Symbol руководства)
        if let Some(idx) = state.items.get(state.sel) {
            draw_symbol(&g, &instr::all()[*idx], sym_area);
        }
        g.frame(sym_area, colors().line);
        y = sym_area.bottom + 10;

        let Some(idx) = state.items.get(state.sel).copied() else {
            g.text(x, y, "Ничего не найдено", colors().dim, false);

            return;
        };
        let info = &instr::all()[idx];

        g.text(x, y, info.op, colors().accent, true);
        y += 24;
        y = draw_paragraph(&g, x, y, w, &wrap(info.title_l(state.lang), 60), colors().text);
        y += 4;
        y = draw_paragraph(&g, x, y, w, &wrap(&format!("{} · {}", info.category.ru(), info.format), 60), colors().dim);
        y += 10;
        y = draw_paragraph(&g, x, y, w, &wrap(info.func_l(state.lang), 60), colors().text);
        y += 12;

        g.text(x, y, "Параметры / Parameters:", colors().dim, true);
        y += 20;
        for p in info.params {
            let role = match p.role {
                Role::Read => "чтение / read",
                Role::Write => "запись / write",
                Role::ReadWrite => "чтение-запись / rw",
            };
            y = draw_paragraph(&g, x, y, w, &wrap(&format!("• {} — {} ({})", p.name, role, p.types), 60), colors().text);
        }
        y += 8;
        for note in info.notes {
            y = draw_paragraph(&g, x, y, w, &wrap(&format!("! {}", note), 60), colors().dim);
        }
        y += 6;
        let _ = draw_paragraph(&g, x, y, w, &wrap(info.source, 60), colors().dim);

    }

    unsafe extern "system" fn lib_proc(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize {
        if msg == WM_NCDESTROY {
            LIB_WINDOW.with(|window| { if window.get() == hwnd { window.set(null_mut()); } });
        }
        if let Some(result)=appearance_message(hwnd,msg,wparam,lparam){return result;}
        dispatch(hwnd, msg, wparam, lparam, library_message)
    }

    unsafe fn library_message(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize, state: &mut LibState) -> isize {
        match msg {
            WM_CREATE => {
                let instance = GetModuleHandleW(null());
                let edit = CreateWindowExW(
                    0,
                    wide("EDIT").as_ptr(),
                    wide("").as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_BORDER | WS_TABSTOP | ES_LEFT | ES_AUTOHSCROLL,
                    10,
                    10,
                    300,
                    26,
                    hwnd,
                    3002usize as *mut c_void,
                    instance,
                    null_mut(),
                );
                let _btn = CreateWindowExW(
                    0,
                    wide("BUTTON").as_ptr(),
                    wide("RU / EN").as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW,
                    318,
                    10,
                    68,
                    26,
                    hwnd,
                    3001usize as *mut c_void,
                    instance,
                    null_mut(),
                );
                let list = CreateWindowExW(
                    0,
                    wide("LISTBOX").as_ptr(),
                    wide("").as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_BORDER | WS_VSCROLL | LBS_NOTIFY | LBS_NOINTEGRALHEIGHT | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS,
                    0,
                    46,
                    392,
                    520,
                    hwnd,
                    3003usize as *mut c_void,
                    instance,
                    null_mut(),
                );
                if edit.is_null() || list.is_null() || _btn.is_null() { return -1; }
                let font = GetStockObject(17); // системный, не удаляется
                SendMessageW(list, 0x0030, font as usize, 1);
                SendMessageW(edit, 0x0030, font as usize, 1);
                state.hwnd = hwnd;
                state.list = list;
                state.edit = edit;
                rebuild_library_menu(hwnd);
                refresh_appearance(hwnd);
                lib_rebuild(state);
                0
            }
            WM_SIZE => {
                let mut client = Rect::default();
                GetClientRect(hwnd, &mut client);
                if state.list.is_null() { return 0; }
                SetWindowPos(state.list, null_mut(), 0, 46, 392, (client.bottom - 46).max(50), 0);
                InvalidateRect(hwnd, null(), 1);
                0
            }
            WM_PAINT => {
                lib_paint(hwnd, state);
                0
            }
            WM_COMMAND => {
                let id = wparam & 0xffff;
                if appearance_command(hwnd,id){return 0;}
                let code = (wparam >> 16) & 0xffff;
                if id == 3001 {
                    state.lang = match state.lang {
                        Lang::Ru => Lang::En,
                        Lang::En => Lang::Ru,
                    };
                    lib_rebuild(state);
                    return 0;
                }
                if id == 3002 && code == 0x0300 {
                    let mut buffer = [0u16; 256];
                    let len = GetWindowTextW(state.edit, buffer.as_mut_ptr(), buffer.len() as i32);
                    state.filter = String::from_utf16_lossy(&buffer[..len.max(0) as usize]);
                    lib_rebuild(state);
                    return 0;
                }
                if id == 3003 && code == 1 {
                    let sel = SendMessageW(state.list, 0x0188, 0, 0);
                    if sel >= 0 {
                        state.sel = sel as usize;
                        InvalidateRect(hwnd, null(), 1);
                    }
                    return 0;
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub unsafe fn show_library(owner: Hwnd, lang: Lang) {
        let _ = open_library(owner, lang);
    }

    unsafe fn open_library(owner: Hwnd, lang: Lang) -> Hwnd {
        let existing = LIB_WINDOW.with(Cell::get);
        if !existing.is_null() && IsWindow(existing) != 0 {
            ShowWindow(existing, SW_SHOW);
            SetFocus(existing);
            return existing;
        }
        let instance = GetModuleHandleW(null());
        let class = wide(LIB_CLASS);
        let wc = WndClassExW {
            cb_size: std::mem::size_of::<WndClassExW>() as u32,
            style: 0x0002 | 0x0001,
            wnd_proc: Some(lib_proc),
            cls_extra: 0,
            wnd_extra: 0,
            instance,
            icon: null_mut(),
            cursor: LoadCursorW(null_mut(), 32512usize as *const u16),
            background: null_mut(),
            menu_name: null(),
            class_name: class.as_ptr(),
            icon_small: null_mut(),
        };
        if RegisterClassExW(&wc) == 0 && GetLastError() != 1410 {
            message(owner, "Не удалось зарегистрировать библиотеку инструкций", true);
            return null_mut();
        }
        let state = WindowState::new(LibState {
            hwnd: null_mut(),
            list: null_mut(),
            edit: null_mut(),
            lang,
            filter: String::new(),
            items: Vec::new(),
            sel: 0,
        }, owner.is_null());
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Библиотека инструкций — cioprg-ladder").as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            980,
            620,
            owner,
            null_mut(),
            instance,
            Rc::as_ptr(&state) as *mut c_void,
        );
        if hwnd.is_null() {
            message(owner, "Не удалось открыть библиотеку инструкций", true);
            return null_mut();
        }
        LIB_WINDOW.with(|window| window.set(hwnd));
        ShowWindow(hwnd, SW_SHOW);
        hwnd
    }


    pub fn run(arguments: Vec<String>) {
        // Журнал падений: если приложение упадёт, причина останется в файле.
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            use std::io::Write;
            let path = std::env::temp_dir().join("cioprg-ladder-crash.log");
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
                let _ = writeln!(f, "{:?}\n{:?}", info, std::time::SystemTime::now());
            }
            prev(info);
        }));
        unsafe {
            initialize_appearance();
            if arguments.iter().any(|a| a == "--library") {
                let hwnd = open_library(null_mut(), Lang::Ru);
                if hwnd.is_null() { std::process::exit(2); }
                message_loop(hwnd, null_mut());
                return;
            }
            let state = WindowState::new(App {
                hwnd: null_mut(),
                edit: null_mut(),
                list: null_mut(),
                program: None,
                index: None,
                entries: Vec::new(),
                list_map: Vec::new(),
                sel: 0,
                sel_prim: None,
                sel_param: None,
                zoom: 1.0,
                left_w: LEFT_W_DEFAULT,
                right_w: RIGHT_W_DEFAULT,
                bottom_h: BOTTOM_H_DEFAULT,
                drag: None,
                pan_x: 0,
                pan_y: 0,
                panning: false,
                drag_point: (0, 0),
                info_scroll: 0,
                scroll: 0,
                hits: Vec::new(),
                hit_pos: None,
                source_line: None,
                query: String::new(),
                file: None,
                names: Names::default(),
                notes: Notes::default(),
                notes_path: PathBuf::new(),
                notes_read_error: false,
                list_items: Vec::new(),
                lang: Lang::Ru,
                tab: Tab::Mnemonics,
                hist: Vec::new(),
                hist_pos: 0,
                sig_scroll: 0,
                mn_scroll: 0,
                hits_scroll: 0,
                sort: SortMode::Address,
                filter: KindFilter::All,
            }, true);

            let instance = GetModuleHandleW(null());
            let class_name = wide(CLASS_NAME);
            let cursor = LoadCursorW(null_mut(), 32512usize as *const u16);
            let wc = WndClassW {
                style: 0x0002 | 0x0001,
                lpfn_wnd_proc: Some(window_proc),
                cb_cls_extra: 0,
                cb_wnd_extra: 0,
                h_instance: instance,
                h_icon: null_mut(),
                h_cursor: cursor,
                hbr_background: null_mut(),
                lpsz_menu_name: null(),
                lpsz_class_name: class_name.as_ptr(),
            };
            if RegisterClassW(&wc) == 0 {
                let code = GetLastError();
                message(null_mut(), &format!("RegisterClassW: ошибка Win32 {}", code), true);
                std::process::exit(2);
            }

            let hwnd = CreateWindowExW(
                0,
                class_name.as_ptr(),
                wide("cioprg-ladder").as_ptr(),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                1500,
                950,
                null_mut(),
                null_mut(),
                instance,
                Rc::as_ptr(&state) as *mut c_void,
            );
            if hwnd.is_null() {
                let code = GetLastError();
                message(null_mut(), &format!("CreateWindowExW: ошибка Win32 {}", code), true);
                std::process::exit(2);
            }
            // Все дочерние окна созданы в WM_CREATE.
            // Первый аргумент-файл: любой существующий файл, кроме самого exe
            // (имя может прийти из проводника, drag&drop или командной строки).
            let exe_path = std::env::current_exe().ok();
            if let Some(file) = arguments.iter().find(|a| {
                !a.starts_with('-')
                    && Path::new(a).is_file()
                    && exe_path.as_deref() != Some(Path::new(a.as_str()))
            }) {
                let path = PathBuf::from(file);
                if path.is_file() {
                    load_file(&mut state.data.borrow_mut(), &path);
                }
            }
            if let Some(pos) = arguments.iter().position(|a| a == "--rung") {
                if let Some(n) = arguments.get(pos + 1).and_then(|v| v.parse::<usize>().ok()) {
                    let mut app = state.data.borrow_mut();
                    if n >= 1 && n <= app.entries.len() {
                        select_entry(&mut app, n - 1);
                    }
                }
            }

            state.flush(hwnd);
            ShowWindow(hwnd, SW_SHOW);
            UpdateWindow(hwnd);
            InvalidateRect(hwnd, null(), 1);

            let accels = [
                Accel { f_virt: FVIRTKEY | FCONTROL, key: b'O' as u16, cmd: CMD_OPEN as u16 },
                Accel { f_virt: FVIRTKEY | FCONTROL, key: b'F' as u16, cmd: CMD_FIND as u16 },
                Accel { f_virt: FVIRTKEY | FCONTROL, key: b'M' as u16, cmd: CMD_NOTE_NET as u16 },
                Accel { f_virt: FVIRTKEY | FCONTROL | FSHIFT, key: b'M' as u16, cmd: CMD_NOTE_SIG as u16 },
                Accel { f_virt: FVIRTKEY | FALT, key: 0x25, cmd: CMD_BACK as u16 },
                Accel { f_virt: FVIRTKEY | FALT, key: 0x27, cmd: CMD_FORWARD as u16 },
                Accel { f_virt: FVIRTKEY | FCONTROL, key: 0xBB, cmd: CMD_ZOOM_IN as u16 },
                Accel { f_virt: FVIRTKEY | FCONTROL, key: 0xBD, cmd: CMD_ZOOM_OUT as u16 },
                Accel { f_virt: FVIRTKEY | FCONTROL, key: b'0' as u16, cmd: CMD_ZOOM_RESET as u16 },
                Accel { f_virt: FVIRTKEY, key: 0x70, cmd: CMD_LIBRARY as u16 },
                Accel { f_virt: FVIRTKEY, key: 0x72, cmd: CMD_NEXT as u16 },
                Accel { f_virt: FVIRTKEY | FSHIFT, key: 0x72, cmd: CMD_PREV as u16 },
                Accel { f_virt: FVIRTKEY, key: 0x73, cmd: CMD_PREV as u16 },
                Accel { f_virt: FVIRTKEY, key: 0x74, cmd: CMD_RELOAD as u16 },
                Accel { f_virt: FVIRTKEY, key: 0x76, cmd: CMD_TAB_MNEM as u16 },
                Accel { f_virt: FVIRTKEY, key: 0x77, cmd: CMD_TAB_SIG as u16 },
                Accel { f_virt: FVIRTKEY, key: 0x78, cmd: CMD_TAB_SRCH as u16 },
            ];
            let accel_table = Accelerator(CreateAcceleratorTableW(accels.as_ptr(), accels.len() as i32));
            message_loop(hwnd, accel_table.0);
            if IsWindow(hwnd) != 0 { DestroyWindow(hwnd); }
        }
    }
    unsafe fn message_loop(hwnd: Hwnd, accel_table: *mut c_void) {
        let mut msg: Msg = std::mem::zeroed();
        loop {
            let result = GetMessageW(&mut msg, null_mut(), 0, 0);
            if result == 0 { break; }
            if result == -1 {
                let code = GetLastError();
                message(hwnd, &format!("GetMessageW: ошибка Win32 {}", code), true);
                if IsWindow(hwnd) != 0 { DestroyWindow(hwnd); }
                std::process::exit(2);
            }
            if accel_table.is_null() || TranslateAcceleratorW(hwnd, accel_table, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    app::run(args);
}

#[cfg(not(windows))]
fn main() {
    println!("ladder-gui: Windows only");
}

#[cfg(test)]
mod csv_export_tests {
    #[test]
    fn fa_02_legacy_csv_creates_new_and_preserves_existing_and_hardlink() {
        use std::{fs, path::PathBuf, sync::atomic::{AtomicU64, Ordering}};
        struct Temp(PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
        }
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = loop {
            let p = std::env::temp_dir().join(format!("ladder-legacy-csv-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            match fs::create_dir(&p) {
                Ok(()) => break Temp(p),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{e}"),
            }
        };
        let export = dir.0.join("program.signals.csv");
        let original = "\u{feff}Address;Type\n#10010;Bit\n";
        super::write_signals_csv(&export, original).unwrap();
        assert_eq!(fs::read(&export).unwrap(), original.as_bytes());
        assert_eq!(super::write_signals_csv(&export, "replacement").unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&export).unwrap(), original.as_bytes());

        let source = dir.0.join("source.lst");
        let alias = dir.0.join("source.signals.csv");
        fs::write(&source, b"untouched source").unwrap();
        fs::hard_link(&source, &alias).unwrap();
        assert!(super::write_signals_csv(&alias, "replacement").is_err());
        assert_eq!(fs::read(&source).unwrap(), b"untouched source");
        assert_eq!(fs::read(&alias).unwrap(), b"untouched source");
    }
}

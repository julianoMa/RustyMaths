//! Accès à la calculatrice (EADK, l'interface des applications NumWorks).
use core::ffi::{c_char, CStr};

pub const SCREEN_WIDTH: u16 = 320;
pub const SCREEN_HEIGHT: u16 = 240;

/// Couleur RGB565.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Color(pub u16);

impl Color {
    pub const fn rgb(r: u16, g: u16, b: u16) -> Self {
        Self((r >> 3) << 11 | (g >> 2) << 5 | b >> 3)
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Point {
    pub x: u16,
    pub y: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

#[repr(u8)]
#[derive(Clone, Copy)]
pub enum Key {
    Left = 0,
    Up = 1,
    Down = 2,
    Right = 3,
    Ok = 4,
    Back = 5,
    Home = 6,
    Xnt = 14,
    Var = 15,
    Toolbox = 16,
    Backspace = 17,
    Exp = 18,
    Ln = 19,
    Log = 20,
    Comma = 22,
    Power = 23,
    Sine = 24,
    Cosine = 25,
    Tangent = 26,
    Pi = 27,
    Sqrt = 28,
    Square = 29,
    Seven = 30,
    Eight = 31,
    Nine = 32,
    LeftParenthesis = 33,
    RightParenthesis = 34,
    Four = 36,
    Five = 37,
    Six = 38,
    Multiplication = 39,
    Division = 40,
    One = 42,
    Two = 43,
    Three = 44,
    Plus = 45,
    Minus = 46,
    Zero = 48,
    Dot = 49,
    Ee = 50,
    Exe = 52,
}

/// Ensemble de touches.
#[derive(Clone, Copy, Default)]
pub struct Keys(u64);

impl Keys {
    pub fn scan() -> Self {
        // SAFETY: appel système sans argument.
        Self(unsafe { eadk_keyboard_scan() })
    }

    pub fn contains(self, key: Key) -> bool {
        self.0 >> key as u8 & 1 != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Les touches qui se répètent quand on les garde enfoncées.
    pub fn repeatable(self) -> Self {
        const KEYS: u64 = 1 << Key::Left as u8
            | 1 << Key::Up as u8
            | 1 << Key::Down as u8
            | 1 << Key::Right as u8
            | 1 << Key::Backspace as u8;
        Self(self.0 & KEYS)
    }

    /// Les touches de `self` absentes de `previous`.
    pub fn newly_pressed(self, previous: Self) -> Self {
        Self(self.0 & !previous.0)
    }
}

pub fn fill_rect(x: u16, y: u16, width: u16, height: u16, color: Color) {
    // SAFETY: structures passées par valeur, au format attendu par eadk.h.
    unsafe { eadk_display_push_rect_uniform(Rect { x, y, width, height }, color) }
}

pub fn draw_text(text: &CStr, x: u16, y: u16, large: bool, fg: Color, bg: Color) {
    // SAFETY: `CStr` garantit le zéro final.
    unsafe { eadk_display_draw_string(text.as_ptr(), Point { x, y }, large, fg, bg) }
}

pub fn wait_for_vblank() {
    // SAFETY: appel système sans argument.
    unsafe {
        eadk_display_wait_for_vblank();
    }
}

pub fn sleep_ms(ms: u32) {
    // SAFETY: appel système sans contrainte sur l'argument.
    unsafe { eadk_timing_msleep(ms) }
}

extern "C" {
    fn eadk_keyboard_scan() -> u64;
    fn eadk_display_push_rect_uniform(rect: Rect, color: Color);
    fn eadk_display_draw_string(
        text: *const c_char,
        point: Point,
        large: bool,
        fg: Color,
        bg: Color,
    );
    fn eadk_display_wait_for_vblank() -> bool;
    fn eadk_timing_msleep(ms: u32);
}

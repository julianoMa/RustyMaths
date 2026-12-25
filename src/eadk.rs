//! Accès à la calculatrice (EADK, l'interface des applications NumWorks).
use core::ffi::{c_char, CStr};
use core::sync::atomic::{AtomicU32, Ordering};

use rustymaths::save;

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
    Shift = 12,
    Xnt = 14,
    Var = 15,
    Toolbox = 16,
    Backspace = 17,
    Exp = 18,
    Ln = 19,
    Log = 20,
    Imaginary = 21,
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

/// Retour est-elle enfoncée ? Regardé pendant les calculs, pour les arrêter.
pub fn wants_stop() -> bool {
    Keys::scan().contains(Key::Back)
}

/// Touches qui ont arrêté un calcul d'avance, en deux moitiés : la calculatrice n'a pas
/// d'`AtomicU64`.
///
/// Seulement avec `load` et `store` : `fetch_or` et `swap` se compilent avec LDREX, qui peut
/// la faire redémarrer. Rien d'autre n'écrit ici, donc cela suffit.
static PRESSED: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];

/// Une touche est-elle enfoncée ? Regardé pendant un calcul d'avance, commencé quand
/// aucune ne l'était. Elle est retenue pour `take_pressed`, même relâchée aussitôt.
pub fn wants_key() -> bool {
    let Keys(keys) = Keys::scan();
    for (half, shift) in PRESSED.iter().zip([0, 32]) {
        half.store(half.load(Ordering::Relaxed) | (keys >> shift) as u32, Ordering::Relaxed);
    }
    keys != 0
}

/// Les touches vues par `wants_key` depuis le dernier appel.
pub fn take_pressed() -> Keys {
    let [low, high] = [&PRESSED[0], &PRESSED[1]].map(|half| {
        let keys = half.load(Ordering::Relaxed);
        half.store(0, Ordering::Relaxed);
        keys
    });
    Keys((high as u64) << 32 | low as u64)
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

/// Un nombre au hasard.
pub fn random() -> u32 {
    // SAFETY: appel système sans argument.
    unsafe { eadk_random() }
}

/// Les octets gardés après la fermeture, si la calculatrice le permet.
#[cfg(target_arch = "wasm32")]
pub fn saved_data() -> Option<&'static mut [u8; save::SIZE]> {
    Some(crate::pc::saved_data())
}

/// Les octets gardés après la fermeture, si la calculatrice le permet. Il n'y a pas
/// d'appel système pour cela : on cherche la zone des scripts Python d'après les en-têtes
/// du système, décrits sur https://yaya-cout.github.io/Nwagyu/. Au moindre doute, `None`.
#[cfg(target_os = "none")]
#[inline(never)]
pub fn saved_data() -> Option<&'static mut [u8; save::SIZE]> {
    /// Début de la mémoire vive, et des deux emplacements possibles du système.
    const N0110: (usize, [usize; 2]) = (0x2000_0000, [0x9001_0000, 0x9041_0000]);
    const N0120: (usize, [usize; 2]) = (0x2400_0000, [0x9002_0000, 0x9042_0000]);
    const USERLAND: u32 = 0xDEC0_EDFE;
    const SLOT: u32 = 0xEFEE_DBBA;
    const STORAGE: u32 = 0xEE0B_DDBA;
    /// La zone fait 42 Ko, et 60 sur d'anciennes versions.
    const SIZES: core::ops::RangeInclusive<usize> = 1024..=65536;

    // SAFETY: lue seulement à des adresses qui existent sur le modèle reconnu.
    let word = |address: usize| unsafe { (address as *const u32).read_volatile() };
    // Lire la mémoire vive de l'autre modèle ferait planter : on le reconnaît d'abord à
    // sa mémoire flash, à la même place sur tous.
    let known = |model: &(usize, [usize; 2])| model.1.iter().any(|&at| word(at) == USERLAND);
    let (ram, slots) = match (known(&N0110), known(&N0120)) {
        (true, false) => N0110,
        (false, true) => N0120,
        _ => return None,
    };
    if word(ram) != SLOT || word(ram + 12) != SLOT {
        return None;
    }
    // Le système en marche.
    let userland = word(ram + 8) as usize;
    if !slots.contains(&userland) || word(userland) != USERLAND {
        return None;
    }
    let (start, size) = (word(userland + 12) as usize, word(userland + 16) as usize);
    let inside = (ram..ram + 0x10_0000).contains(&start);
    if !inside || start % 4 != 0 || size % 4 != 0 || !SIZES.contains(&size) {
        return None;
    }
    if word(start) != STORAGE || word(start + 4 + size) != STORAGE {
        return None;
    }
    // SAFETY: cette zone appartient au système, qui attend la fin de l'application. Elle
    // est hors de notre mémoire, et chaque référence est lâchée avant l'appel suivant.
    save::find(unsafe { core::slice::from_raw_parts_mut((start + 4) as *mut u8, size) })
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
    fn eadk_random() -> u32;
}

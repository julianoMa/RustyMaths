//! Version PC : les appels système de la calculatrice, refaits pour le navigateur.
//!
//! `pc/page.html` lance `pc_start`, puis `pc_step` à chaque tour de boucle avec les
//! touches enfoncées, et affiche l'image qui se trouve à `pc_screen`.
use core::ffi::{c_char, CStr};
use core::ptr::{addr_of, addr_of_mut};
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

use rustymaths::memory::Memory;
use rustymaths::model::Model;
use rustymaths::save;

use crate::app::App;
use crate::eadk::{Color, Point, Rect, SCREEN_HEIGHT, SCREEN_WIDTH};

const WIDTH: usize = SCREEN_WIDTH as usize;
const HEIGHT: usize = SCREEN_HEIGHT as usize;

type Rgba = [u8; 4];

static WEIGHTS: &[u8] = include_bytes!("../assets/weights.bin");
/// Écrite par `outils/police.py`.
static FONT: &[u8] = include_bytes!("../pc/police.bin");
/// Taille des caractères, en grand et en petit.
const LARGE: (usize, usize) = (10, 18);
const SMALL: (usize, usize) = (7, 14);
const LARGE_AREA: usize = LARGE.0 * LARGE.1;
const GLYPH: usize = 4 + LARGE_AREA + SMALL.0 * SMALL.1;

static KEYS: AtomicU64 = AtomicU64::new(0);
/// Le hasard vient de la page.
static RANDOM: AtomicU32 = AtomicU32::new(0);
static mut SCREEN: [Rgba; WIDTH * HEIGHT] = [[0, 0, 0, 255]; WIDTH * HEIGHT];
/// La page le recopie dans le navigateur.
static mut SAVED: [u8; save::SIZE] = [0; save::SIZE];
static mut MEMORY: Memory = Memory::new();
static mut APP: Option<App<'static>> = None;

/// À appeler une seule fois : la page recharge le module pour relancer l'application.
/// `random` est un nombre au hasard. Faux si les poids sont invalides.
#[no_mangle]
pub extern "C" fn pc_start(random: u32) -> bool {
    RANDOM.store(random, Ordering::Relaxed);
    let Ok(model) = Model::load(WEIGHTS) else { return false };
    // SAFETY: un seul fil d'exécution, et `pc_start` n'est appelée qu'une fois : ce
    // sont les seules références à MEMORY et à APP.
    let (memory, app) = unsafe { (&mut *addr_of_mut!(MEMORY), &mut *addr_of_mut!(APP)) };
    app.insert(App::new(model, memory)).start();
    true
}

/// Un tour de boucle avec les touches `keys` ; faux quand l'application se ferme.
#[no_mangle]
pub extern "C" fn pc_step(keys: u64) -> bool {
    KEYS.store(keys, Ordering::Relaxed);
    // SAFETY: un seul fil d'exécution, et aucune autre référence à APP n'est gardée.
    unsafe { &mut *addr_of_mut!(APP) }.as_mut().is_some_and(App::step)
}

/// L'écran : 320 x 240 pixels, en rouge, vert, bleu et opacité.
#[no_mangle]
pub extern "C" fn pc_screen() -> *const Rgba {
    addr_of!(SCREEN).cast()
}

/// Ce que la page doit garder : à remettre avant `pc_start`, à relire après `pc_step`.
#[no_mangle]
pub extern "C" fn pc_save_ptr() -> *mut u8 {
    addr_of_mut!(SAVED).cast()
}

#[no_mangle]
pub extern "C" fn pc_save_len() -> usize {
    save::SIZE
}

pub fn saved_data() -> &'static mut [u8; save::SIZE] {
    // SAFETY: un seul fil d'exécution, et chaque référence est lâchée avant l'appel suivant.
    unsafe { &mut *addr_of_mut!(SAVED) }
}

fn rgba(Color(c): Color) -> Rgba {
    let (r, g, b) = (c >> 11, c >> 5 & 63, c & 31);
    [(r << 3 | r >> 2) as u8, (g << 2 | g >> 4) as u8, (b << 3 | b >> 2) as u8, 255]
}

/// Change le pixel (x, y) avec `paint`, s'il est dans l'écran.
fn pixel(x: usize, y: usize, paint: impl FnOnce(&mut Rgba)) {
    if x < WIDTH && y < HEIGHT {
        // SAFETY: un seul fil d'exécution ; la référence ne sort pas d'ici.
        paint(unsafe { &mut (*addr_of_mut!(SCREEN))[y * WIDTH + x] });
    }
}

fn fill(x: usize, y: usize, width: usize, height: usize, color: Rgba) {
    for y in y..y + height {
        for x in x..x + width {
            pixel(x, y, |p| *p = color);
        }
    }
}

/// Opacité des pixels d'un caractère, ou de `?` s'il manque à la police.
fn glyph(c: char, large: bool) -> &'static [u8] {
    let find = |c: char| FONT.chunks_exact(GLYPH).find(|g| g[..4] == (c as u32).to_le_bytes());
    let pixels = find(c).or_else(|| find('?')).map_or(&[][..], |g| &g[4..]);
    let (big, little) = pixels.split_at(LARGE_AREA.min(pixels.len()));
    if large {
        big
    } else {
        little
    }
}

#[no_mangle]
extern "C" fn eadk_display_push_rect_uniform(rect: Rect, color: Color) {
    let [x, y, width, height] = [rect.x, rect.y, rect.width, rect.height].map(usize::from);
    fill(x, y, width, height, rgba(color));
}

#[no_mangle]
unsafe extern "C" fn eadk_display_draw_string(
    text: *const c_char,
    point: Point,
    large: bool,
    fg: Color,
    bg: Color,
) {
    // SAFETY: `eadk::draw_text` part d'un `CStr`.
    let text = unsafe { CStr::from_ptr(text) }.to_str().unwrap_or("?");
    let (width, height) = if large { LARGE } else { SMALL };
    let (fg, bg) = (rgba(fg), rgba(bg));
    let (mut x, y) = (point.x as usize, point.y as usize);
    for c in text.chars() {
        // Un accent se dessine sur la lettre qui le précède.
        if matches!(c, '\u{300}' | '\u{301}') {
            x = x.saturating_sub(width);
        } else {
            fill(x, y, width, height, bg);
        }
        for (i, &opacity) in glyph(c, large).iter().enumerate() {
            pixel(x + i % width, y + i / width, |p| {
                let opacity = opacity as i32;
                for (p, fg) in p.iter_mut().zip(fg) {
                    *p = (*p as i32 + (fg as i32 - *p as i32) * opacity / 255) as u8;
                }
            });
        }
        x += width;
    }
}

#[no_mangle]
extern "C" fn eadk_keyboard_scan() -> u64 {
    KEYS.load(Ordering::Relaxed)
}

#[no_mangle]
extern "C" fn eadk_display_wait_for_vblank() -> bool {
    true
}

/// La page attend elle-même entre deux tours de boucle.
#[no_mangle]
extern "C" fn eadk_timing_msleep(_: u32) {}

#[no_mangle]
extern "C" fn eadk_random() -> u32 {
    RANDOM.load(Ordering::Relaxed)
}

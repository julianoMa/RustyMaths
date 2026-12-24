//! RustyMaths, application NumWorks : dérivées, primitives, équations et limites
//! calculées par un petit transformer embarqué, tableaux de signe et de variation.
//!
//! Le binaire existe pour la calculatrice et, avec `pc.rs`, pour le navigateur ;
//! ailleurs, `main` est vide pour que `cargo test` puisse compiler le projet.
#![cfg_attr(target_os = "none", no_std, no_main)]

#[cfg(any(target_os = "none", target_arch = "wasm32"))]
mod app;
#[cfg(any(target_os = "none", target_arch = "wasm32"))]
mod curve_view;
#[cfg(any(target_os = "none", target_arch = "wasm32"))]
mod eadk;
#[cfg(any(target_os = "none", target_arch = "wasm32"))]
mod loading_view;
#[cfg(target_arch = "wasm32")]
mod pc;
#[cfg(any(target_os = "none", target_arch = "wasm32"))]
mod settings_view;
#[cfg(any(target_os = "none", target_arch = "wasm32"))]
mod steps_view;
#[cfg(any(target_os = "none", target_arch = "wasm32"))]
mod table_view;
#[cfg(any(target_os = "none", target_arch = "wasm32"))]
mod ui;

#[cfg(not(target_os = "none"))]
fn main() {}

#[cfg(target_os = "none")]
mod device {
    use core::panic::PanicInfo;
    use core::ptr::addr_of_mut;

    use rustymaths::memory::Memory;
    use rustymaths::model::Model;

    use crate::app::App;
    use crate::eadk::{self, Color, SCREEN_HEIGHT, SCREEN_WIDTH};

    #[used]
    #[link_section = ".rodata.eadk_app_name"]
    #[no_mangle]
    static eadk_app_name: [u8; 11] = *b"RustyMaths\0";

    #[used]
    #[link_section = ".rodata.eadk_api_level"]
    #[no_mangle]
    static eadk_api_level: u32 = 0;

    const ICON: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/icon.nwi"));

    #[used]
    #[link_section = ".rodata.eadk_app_icon"]
    #[no_mangle]
    static eadk_app_icon: [u8; ICON.len()] = *include_bytes!(concat!(env!("OUT_DIR"), "/icon.nwi"));

    static WEIGHTS: &[u8] = include_bytes!("../assets/weights.bin");
    static mut MEMORY: Memory = Memory::new();

    #[no_mangle]
    extern "C" fn main() -> i32 {
        match Model::load(WEIGHTS) {
            Ok(model) => {
                // SAFETY: `main` n'est appelée qu'une fois, sur l'unique fil
                // d'exécution : c'est la seule référence à MEMORY.
                let memory = unsafe { &mut *addr_of_mut!(MEMORY) };
                App::new(model, memory).run();
                0
            }
            Err(_) => fatal(c"Erreur: poids invalides", 30),
        }
    }

    fn fatal(message: &core::ffi::CStr, x: u16) -> ! {
        let (black, white) = (Color(0x0000), Color(0xFFFF));
        eadk::fill_rect(0, 0, SCREEN_WIDTH, SCREEN_HEIGHT, black);
        eadk::draw_text(message, x, 110, true, white, black);
        loop {
            eadk::sleep_ms(1000);
        }
    }

    #[panic_handler]
    fn panic(_: &PanicInfo) -> ! {
        fatal(c"Erreur interne", 90)
    }
}

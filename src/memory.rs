//! Mémoire partagée entre le modèle et l'étude de fonction.
//!
//! Chacun écrase le contenu de l'autre. Une étude terminée peut être mise de côté, pour la
//! retrouver après un autre calcul.
use core::mem::{ManuallyDrop, MaybeUninit};
use core::ptr::{addr_of, addr_of_mut, copy_nonoverlapping};

use crate::history::History;
use crate::model::State;
use crate::study::Workspace;

union Slot {
    state: ManuallyDrop<State>,
    workspace: ManuallyDrop<MaybeUninit<Workspace>>,
}

/// À placer en statique, pas sur la pile.
pub struct Memory {
    slot: Slot,
    /// `slot` contient un `Workspace` initialisé, et non un `State`.
    holds_workspace: bool,
    /// Numéro du calcul fait dans `slot` : il change à chaque nouveau calcul.
    id: u32,
    /// Une étude mise de côté et son numéro, ou 0 s'il n'y en a pas.
    aside: MaybeUninit<Workspace>,
    aside_id: u32,
    /// L'étude à lire est `aside`, et non celle de `slot`.
    reads_aside: bool,
    pub history: History,
}

impl Memory {
    pub const fn new() -> Self {
        Self {
            slot: Slot { state: ManuallyDrop::new(State::new()) },
            holds_workspace: false,
            id: 0,
            // Des zéros ne prennent pas de place dans le fichier.
            aside: MaybeUninit::zeroed(),
            aside_id: 0,
            reads_aside: false,
            history: History::new(),
        }
    }

    /// Numéro du dernier calcul, pour `holds`, `show` et `set_aside`.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// L'étude `id` est-elle toujours en mémoire ?
    pub fn holds(&self, id: u32) -> bool {
        id != 0 && (id == self.aside_id || id == self.id && self.holds_workspace)
    }

    /// Choisit l'étude que donnent `current` et `workspace`, si elle est en mémoire.
    pub fn show(&mut self, id: u32) {
        if self.holds(id) {
            self.reads_aside = id == self.aside_id;
        }
    }

    /// Protège l'étude `id` des prochains calculs, à la place de la précédente.
    pub fn set_aside(&mut self, id: u32) {
        if self.holds(id) && id != self.aside_id {
            // SAFETY: les deux places sont distinctes et de même type, et une étude ne
            // contient aucun pointeur vers elle-même.
            unsafe {
                let from = addr_of!(self.slot.workspace).cast::<MaybeUninit<Workspace>>();
                copy_nonoverlapping(from, addr_of_mut!(self.aside), 1);
            }
            self.aside_id = id;
        }
    }

    /// Réserve `slot` à un nouveau calcul.
    fn start(&mut self) {
        self.id = self.id.wrapping_add(1).max(1);
        self.reads_aside = false;
    }

    /// Mémoire du modèle ; efface l'étude en cours.
    pub fn state(&mut self) -> &mut State {
        self.start();
        if self.holds_workspace {
            self.holds_workspace = false;
            // SAFETY: `State` ne contient que des entiers et des flottants, pour
            // lesquels des octets nuls sont valides.
            unsafe { addr_of_mut!(self.slot.state).write_bytes(0, 1) };
        }
        // SAFETY: `slot` contient un `State` valide, de naissance ou ci-dessus.
        unsafe { &mut self.slot.state }
    }

    /// Mémoire vierge pour une nouvelle étude.
    pub fn new_workspace(&mut self) -> &mut Workspace {
        self.start();
        self.holds_workspace = true;
        // SAFETY: un `MaybeUninit` accepte n'importe quel contenu ; `init` le
        // remplit entièrement et ne peut pas échouer.
        Workspace::init(unsafe { &mut self.slot.workspace })
    }

    /// La dernière étude, ou celle choisie par `show`, seulement pour la lire.
    pub fn current(&self) -> Option<&Workspace> {
        if self.reads_aside {
            // SAFETY: d'après `reads_aside`, `set_aside` a rempli `aside`.
            return Some(unsafe { self.aside.assume_init_ref() });
        }
        // SAFETY: comme pour `workspace`.
        self.holds_workspace.then(|| unsafe { (*self.slot.workspace).assume_init_ref() })
    }

    /// La dernière étude, ou celle choisie par `show`, si elle est toujours en mémoire.
    pub fn workspace(&mut self) -> Option<&mut Workspace> {
        if self.reads_aside {
            // SAFETY: comme pour `current`.
            return Some(unsafe { self.aside.assume_init_mut() });
        }
        // SAFETY: d'après `holds_workspace`, `new_workspace` a rempli `slot`.
        self.holds_workspace.then(|| unsafe { (*self.slot.workspace).assume_init_mut() })
    }
}

impl Default for Memory {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::study::Kind;
    use std::boxed::Box;

    /// Calcule un tableau et renvoie son numéro.
    fn study(memory: &mut Memory, expr: &[u8]) -> u32 {
        memory.new_workspace().study(Kind::Sign, expr, b"").unwrap();
        memory.id()
    }

    fn columns(memory: &mut Memory, id: u32) -> usize {
        memory.show(id);
        let count = memory.workspace().unwrap().table().columns().len();
        assert_eq!(memory.current().unwrap().table().columns().len(), count);
        count
    }

    #[test]
    fn mise_de_cote() {
        let mut memory = Box::new(Memory::new());
        assert!(!memory.holds(0) && memory.workspace().is_none());
        // Trois colonnes, puis quatre : les zéros et les deux infinis.
        let first = study(&mut memory, b"x");
        memory.set_aside(first);
        assert_eq!(columns(&mut memory, first), 3);
        let second = study(&mut memory, b"x^2-1");
        assert!(memory.holds(first) && memory.holds(second));
        assert_eq!((columns(&mut memory, first), columns(&mut memory, second)), (3, 4));
        // Le modèle n'efface que le dernier calcul.
        memory.state();
        assert!(memory.holds(first) && !memory.holds(second) && !memory.holds(memory.id()));
        assert!(memory.workspace().is_none());
        assert_eq!(columns(&mut memory, first), 3);
        // Un numéro perdu ne change rien.
        memory.set_aside(second);
        memory.show(second);
        assert_eq!(columns(&mut memory, first), 3);
        let third = study(&mut memory, b"x^2-1");
        memory.set_aside(third);
        assert!(!memory.holds(first) && memory.holds(third));
        study(&mut memory, b"x");
        assert_eq!(columns(&mut memory, third), 4);
    }
}

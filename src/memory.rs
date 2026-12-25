//! Mémoire partagée entre le modèle et l'étude de fonction.
//!
//! La calculatrice n'a pas la place de garder les deux à la fois, ni deux études : chaque
//! calcul écrase le précédent. Elle ne laisse qu'environ 100 Ko à une application, et refuse
//! d'installer celle qui en réserve plus.
use core::mem::{ManuallyDrop, MaybeUninit};
use core::ptr::addr_of_mut;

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
    pub history: History,
}

impl Memory {
    pub const fn new() -> Self {
        Self {
            slot: Slot { state: ManuallyDrop::new(State::new()) },
            holds_workspace: false,
            id: 0,
            history: History::new(),
        }
    }

    /// Numéro du dernier calcul, pour `holds`.
    pub fn id(&self) -> u32 {
        self.id
    }

    /// L'étude `id` est-elle toujours en mémoire ?
    pub fn holds(&self, id: u32) -> bool {
        id == self.id && self.holds_workspace
    }

    /// Réserve `slot` à un nouveau calcul.
    fn start(&mut self) {
        self.id = self.id.wrapping_add(1);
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

    /// La dernière étude, seulement pour la lire.
    pub fn current(&self) -> Option<&Workspace> {
        // SAFETY: comme pour `workspace`.
        self.holds_workspace.then(|| unsafe { (*self.slot.workspace).assume_init_ref() })
    }

    /// La dernière étude, si elle est toujours en mémoire.
    pub fn workspace(&mut self) -> Option<&mut Workspace> {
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

    #[test]
    fn un_seul_calcul_en_memoire() {
        let mut memory = Box::new(Memory::new());
        assert!(!memory.holds(memory.id()) && memory.workspace().is_none());
        memory.new_workspace().study(Kind::Sign, b"x", b"").unwrap();
        let first = memory.id();
        assert!(memory.holds(first));
        memory.new_workspace().study(Kind::Sign, b"x^2-1", b"").unwrap();
        let second = memory.id();
        assert!(!memory.holds(first) && memory.holds(second));
        // Le modèle aussi efface l'étude.
        memory.state();
        assert!(!memory.holds(second) && !memory.holds(memory.id()));
        assert!(memory.workspace().is_none());
    }
}

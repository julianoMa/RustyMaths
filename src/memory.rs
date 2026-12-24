//! Mémoire partagée entre le modèle et l'étude de fonction.
//!
//! La calculatrice n'a pas la place de garder les deux à la fois : chacun
//! écrase le contenu de l'autre.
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
    /// Change à chaque fois que `slot` est donné à un nouveau calcul.
    uses: u32,
    pub history: History,
}

impl Memory {
    pub const fn new() -> Self {
        Self {
            slot: Slot { state: ManuallyDrop::new(State::new()) },
            holds_workspace: false,
            uses: 0,
            history: History::new(),
        }
    }

    /// Tant que ce nombre ne change pas, le dernier calcul est toujours en mémoire.
    pub fn uses(&self) -> u32 {
        self.uses
    }

    /// Mémoire du modèle ; efface l'étude en cours.
    pub fn state(&mut self) -> &mut State {
        self.uses = self.uses.wrapping_add(1);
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
        self.uses = self.uses.wrapping_add(1);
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

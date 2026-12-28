//! `IEnumExplorerCommand` over the entries of one menu.

use std::sync::atomic::{AtomicUsize, Ordering};

use windows::core::{implement, Result};
use windows::Win32::Foundation::{E_FAIL, S_FALSE, S_OK};
use windows::Win32::UI::Shell::{
    IEnumExplorerCommand, IEnumExplorerCommand_Impl, IExplorerCommand,
};

use super::layout::Item;
use crate::dll_exports::ModuleRef;

#[implement(IEnumExplorerCommand)]
pub struct EntryEnumerator {
    items: Vec<Item>,
    index: AtomicUsize,
    _module: ModuleRef,
}

impl EntryEnumerator {
    pub fn new(items: Vec<Item>) -> Self {
        Self { items, index: AtomicUsize::new(0), _module: ModuleRef::new() }
    }
}

impl IEnumExplorerCommand_Impl for EntryEnumerator_Impl {
    fn Next(
        &self,
        celt: u32,
        puicommand: *mut Option<IExplorerCommand>,
        pcelt_fetched: *mut u32,
    ) -> windows_core::HRESULT {
        if puicommand.is_null() {
            return E_FAIL;
        }
        unsafe {
            if !pcelt_fetched.is_null() {
                *pcelt_fetched = 0;
            }

            let mut idx = self.index.load(Ordering::Relaxed);
            let mut fetched: u32 = 0;

            for i in 0..celt {
                if idx >= self.items.len() { break; }
                let item = self.items[idx].to_command();
                // The caller's array is uninitialized: write without dropping.
                puicommand.add(i as usize).write(Some(item));
                idx += 1;
                fetched += 1;
            }

            self.index.store(idx, Ordering::Relaxed);
            if !pcelt_fetched.is_null() {
                *pcelt_fetched = fetched;
            }

            if fetched == celt { S_OK } else { S_FALSE }
        }
    }

    fn Skip(&self, celt: u32) -> Result<()> {
        let new_idx = self.index.load(Ordering::Relaxed).saturating_add(celt as usize).min(self.items.len());
        self.index.store(new_idx, Ordering::Relaxed);
        Ok(())
    }

    fn Reset(&self) -> Result<()> {
        self.index.store(0, Ordering::Relaxed);
        Ok(())
    }

    fn Clone(&self) -> Result<IEnumExplorerCommand> {
        let clone = EntryEnumerator {
            items: self.items.clone(),
            index: AtomicUsize::new(self.index.load(Ordering::Relaxed)),
            _module: ModuleRef::new(),
        };
        Ok(IEnumExplorerCommand::from(clone))
    }
}

// Suppress clippy warning for the unused param name; required by trait signature.
#[allow(unused_variables)]
const fn _suppress_dead() {}

//! COM interop layer.
//!
//! The `windows` crate generates the bulk of the Shell interfaces we need
//! (`IExplorerCommand`, `IEnumExplorerCommand`, `IClassFactory`, `IShellItemArray`).
//! This module holds constants, CLSIDs, and any thin wrappers we add on top.

use windows_core::GUID;

/// Stable CLSID for the top-level "Claude Projects" cascade command.
/// Advertised in `AppxManifest.xml`; Windows Shell instantiates the root command via this.
pub const CLSID_ROOT_COMMAND: GUID = GUID::from_u128(0x7E52B3A9_4C3E_4E6A_9C0F_8B2D1A5F6C7D);

//! Deterministic color assignment via FNV-1a 32-bit hash.
//!
//! Iterates over **Unicode code points** (not UTF-8 bytes) so that for the common
//! ASCII project names the result is byte-equivalent to iterating bytes, and
//! non-ASCII names still produce a stable value.
//!
//! The same project name always maps to the same palette index, across machines,
//! runs, and Rust versions — guaranteed by the deterministic algorithm.

/// FNV-1a offset basis (32-bit).
const FNV_OFFSET_BASIS: u32 = 2_166_136_261;

/// FNV-1a prime (32-bit).
const FNV_PRIME: u32 = 16_777_619;

/// Computes the FNV-1a 32-bit hash of a string, iterating code points.
pub fn fnv1a_32(s: &str) -> u32 {
    let mut hash: u32 = FNV_OFFSET_BASIS;
    for ch in s.chars() {
        let cp = ch as u32;
        // XOR accepts up to a 32-bit value; wrapping multiplication matches
        // the canonical FNV-1a spec.
        hash ^= cp;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

/// Maps a name to a deterministic entry in `palette`. Returns the default color
/// `#888888` when the palette is empty (defensive default).
pub fn color_for_name<'p>(name: &str, palette: &'p [String]) -> &'p str {
    if palette.is_empty() {
        return "#888888";
    }
    let idx = (fnv1a_32(name) as usize) % palette.len();
    &palette[idx]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_deterministic() {
        assert_eq!(fnv1a_32("0day"), fnv1a_32("0day"));
        assert_ne!(fnv1a_32("0day"), fnv1a_32("helper"));
    }

    #[test]
    fn hash_of_empty_is_offset_basis() {
        assert_eq!(fnv1a_32(""), FNV_OFFSET_BASIS);
    }

    #[test]
    fn color_selection_is_stable() {
        let palette: Vec<String> = vec!["#E74C3C", "#27AE60", "#00BFFF", "#7CFC00"]
            .into_iter()
            .map(String::from)
            .collect();
        let a = color_for_name("0day", &palette);
        let b = color_for_name("0day", &palette);
        assert_eq!(a, b);
    }

    #[test]
    fn color_selection_distributes() {
        let palette: Vec<String> = (0..8).map(|i| format!("#C0{:02X}00", i * 16)).collect();
        // Should not all map to the same color for a handful of names.
        let names = ["0day", "helper", "app", "test", "grandstream", "pdf-tools"];
        let colors: std::collections::HashSet<&str> =
            names.iter().map(|n| color_for_name(n, &palette)).collect();
        assert!(colors.len() > 1, "palette distribution is degenerate");
    }

    #[test]
    fn empty_palette_returns_default() {
        let empty: Vec<String> = vec![];
        assert_eq!(color_for_name("anything", &empty), "#888888");
    }

    /// Known-good vector: FNV-1a of "foobar" is 0xBF9CF968 per the reference spec.
    #[test]
    fn matches_reference_vector() {
        assert_eq!(fnv1a_32("foobar"), 0xBF9CF968);
    }
}

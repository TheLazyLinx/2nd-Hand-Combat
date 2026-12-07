//! Compile-time helpers for catalog tables built from ordered parts.
//!
//! A table (items, weapons, units, bayonets) is written once as a list of parts, joined in order at
//! compile time. Test-only entries are a last part that is empty outside `cfg(test)`, so production
//! entries keep the same positions in every build.

/// Total length of `parts`, for sizing the joined array.
pub(crate) const fn part_total<T>(parts: &[&[T]]) -> usize {
    let mut total = 0;
    let mut p = 0;
    while p < parts.len() {
        total += parts[p].len();
        p += 1;
    }
    total
}

/// Concatenates `parts` in order. Fails the build if `N` is not the parts' total length.
pub(crate) const fn join<T: Copy, const N: usize>(parts: &[&[T]]) -> [T; N] {
    let mut out = [parts[0][0]; N];
    let mut n = 0;
    let mut p = 0;
    while p < parts.len() {
        let mut i = 0;
        while i < parts[p].len() {
            out[n] = parts[p][i];
            n += 1;
            i += 1;
        }
        p += 1;
    }
    assert!(n == N, "table part total does not match the table length");
    out
}

/// String equality usable in `const` contexts.
pub(crate) const fn str_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_keeps_part_order_and_skips_empty_parts() {
        const EMPTY: &[u8] = &[];
        const PARTS: &[&[u8]] = &[&[1, 2], EMPTY, &[3]];
        const JOINED: [u8; part_total(PARTS)] = join(PARTS);
        assert_eq!(JOINED, [1, 2, 3]);
    }

    #[test]
    fn str_eq_compares_whole_strings() {
        assert!(str_eq("lebel-1886", "lebel-1886"));
        assert!(!str_eq("lebel-1886", "lebel-188"));
        assert!(!str_eq("c96", "c97"));
        assert!(str_eq("", ""));
    }
}

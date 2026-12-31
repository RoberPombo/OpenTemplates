//! Operaciones inmutables de colecciones, portadas de
//! `domain/shared/collections.ts`.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

/// Toggle inmutable de un Set: añade si falta, quita si ya está.
pub fn toggle_set_value<T: Eq + Hash + Clone>(previous: &HashSet<T>, value: T) -> HashSet<T> {
    let mut next = previous.clone();
    if !next.remove(&value) {
        next.insert(value);
    }
    next
}

/// Toggle inmutable de un Map: quita la clave si existe, si no la fija.
pub fn toggle_map_value<K: Eq + Hash + Clone, V: Clone>(
    previous: &HashMap<K, V>,
    key: K,
    value: V,
) -> HashMap<K, V> {
    let mut next = previous.clone();
    if next.contains_key(&key) {
        next.remove(&key);
    } else {
        next.insert(key, value);
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_set_adds_and_removes_without_mutating_original() {
        let original = HashSet::from(["a"]);
        let added = toggle_set_value(&original, "b");
        assert_eq!(added, HashSet::from(["a", "b"]));
        assert_eq!(original, HashSet::from(["a"]));
        assert_eq!(
            toggle_set_value(&added, "a"),
            HashSet::from(["b"])
        );
    }

    #[test]
    fn toggle_map_sets_or_removes_without_mutating_original() {
        let original = HashMap::from([("a", 1)]);
        let added = toggle_map_value(&original, "b", 2);
        assert_eq!(added, HashMap::from([("a", 1), ("b", 2)]));
        assert_eq!(original, HashMap::from([("a", 1)]));
        assert_eq!(
            toggle_map_value(&added, "a", 9),
            HashMap::from([("b", 2)])
        );
    }
}

//! A BK-tree: finds every fingerprint within a few bits of a query without
//! comparing against all of them.
//!
//! How it works, in one paragraph: each node holds one fingerprint, and its
//! children are filed under their distance to it ("child at distance 3",
//! "child at distance 12"...). Distances obey the triangle inequality: if the
//! query is 20 bits from a node and we want matches within 5 bits, a match
//! must sit between 15 and 25 bits from that node. So only the children filed
//! under 15..=25 can lead to a match, and every other branch is skipped.

use crate::{Fingerprint, Match, Orientation, similarity_to_max_distance};

// Rust topic: storing a tree without pointers.
// A tree where nodes own their children (`Box<Node>`) works, but fights the
// borrow checker as soon as you walk and modify it. The common Rust pattern
// is an "arena": every node lives in one `Vec`, and links are indexes into
// it (`usize`), like foreign keys pointing at rows in a table.

#[derive(Debug, Clone)]
struct Node<K> {
    fingerprint: Fingerprint,
    key: K,
    /// `(distance, index of child node)`. A node has at most 65 children
    /// (distances 0..=64), so a small Vec beats a HashMap here.
    children: Vec<(u32, usize)>,
}

/// An index of fingerprints for fast "what looks like this?" lookups.
///
/// ```
/// use image_twins::{BkTree, Fingerprint};
///
/// let mut tree = BkTree::new();
/// tree.insert(Fingerprint::from_i64(0b1111), 12_u64);
/// tree.insert(Fingerprint::from_i64(-1), 13);
///
/// let found = tree.find(Fingerprint::from_i64(0b0111), 85);
/// assert_eq!(found[0].key, 12);
/// ```
#[derive(Debug, Clone)]
pub struct BkTree<K> {
    nodes: Vec<Node<K>>,
}

// Rust topic: `Default`. Implementing it lets `BkTree::default()` and
// `#[derive(Default)]` on structs that contain a tree work. Clippy asks for it
// whenever there's a `new()` with no arguments.
impl<K> Default for BkTree<K> {
    fn default() -> Self {
        Self { nodes: Vec::new() }
    }
}

impl<K: Copy> BkTree<K> {
    /// An empty tree.
    pub fn new() -> Self {
        Self::default()
    }

    /// How many fingerprints the tree holds.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// True when the tree holds nothing.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Add a fingerprint with the caller's key (a database id, a file name...).
    /// The same fingerprint can be added more than once with different keys.
    pub fn insert(&mut self, fingerprint: Fingerprint, key: K) {
        let new_index = self.nodes.len();
        self.nodes.push(Node {
            fingerprint,
            key,
            children: Vec::new(),
        });
        if new_index == 0 {
            return; // The first node is the root.
        }

        // Walk down from the root: at each node, follow the child filed under
        // our distance; if there's none, become that child.
        let mut current = 0;
        loop {
            let distance = self.nodes[current].fingerprint.distance(&fingerprint);

            // `iter().find(...)` looks for the first matching child, like
            // Laravel's `$collection->first(fn ...)`. `map` pulls out the index.
            let next = self.nodes[current]
                .children
                .iter()
                .find(|(d, _)| *d == distance)
                .map(|&(_, index)| index);

            match next {
                Some(child) => current = child,
                None => {
                    self.nodes[current].children.push((distance, new_index));
                    return;
                }
            }
        }
    }

    /// Every stored fingerprint at least `threshold` percent similar to
    /// `target`, most similar first. Same results as [`crate::find_similar`],
    /// usually after far fewer comparisons.
    pub fn find(&self, target: Fingerprint, threshold: u8) -> Vec<Match<K>> {
        let mut matches = Vec::new();
        // `let ... else`: no distance can reach the threshold, nothing to find.
        let Some(max_distance) = similarity_to_max_distance(threshold) else {
            return matches;
        };
        if self.nodes.is_empty() {
            return matches;
        }

        // Rust topic: iteration instead of recursion. A `Vec` used as a stack
        // of "nodes still to visit" does what a recursive function would, with
        // no risk of overflowing the call stack on a deep tree.
        let mut to_visit = vec![0_usize];
        while let Some(index) = to_visit.pop() {
            let node = &self.nodes[index];
            let distance = node.fingerprint.distance(&target);
            if distance <= max_distance {
                matches.push(Match {
                    key: node.key,
                    similarity: node.fingerprint.similarity(&target),
                    orientation: Orientation::Original,
                });
            }

            // The triangle inequality: only children filed between
            // `distance - max` and `distance + max` can hold a match.
            // `saturating_sub` stops at 0 instead of underflowing, since `u32`
            // can't go negative (in debug builds that would panic).
            let low = distance.saturating_sub(max_distance);
            let high = distance + max_distance;
            to_visit.extend(
                node.children
                    .iter()
                    .filter(|(d, _)| (low..=high).contains(d))
                    .map(|&(_, child)| child),
            );
        }

        matches.sort_by_key(|m| std::cmp::Reverse(m.similarity));
        matches
    }

    /// How many fingerprints a [`find`](Self::find) compares against. Used by
    /// the benchmark to show how much of the tree a search skips.
    pub fn comparisons(&self, target: Fingerprint, threshold: u8) -> usize {
        let Some(max_distance) = similarity_to_max_distance(threshold) else {
            return 0;
        };
        let mut count = 0;
        let mut to_visit = if self.nodes.is_empty() {
            vec![]
        } else {
            vec![0]
        };
        while let Some(index) = to_visit.pop() {
            count += 1;
            let node = &self.nodes[index];
            let distance = node.fingerprint.distance(&target);
            let low = distance.saturating_sub(max_distance);
            let high = distance + max_distance;
            to_visit.extend(
                node.children
                    .iter()
                    .filter(|(d, _)| (low..=high).contains(d))
                    .map(|&(_, child)| child),
            );
        }
        count
    }
}

// Rust topic: `FromIterator`. Implementing it makes `.collect::<BkTree<_>>()`
// work, the same way `.collect::<Vec<_>>()` does.
impl<K: Copy> FromIterator<(K, Fingerprint)> for BkTree<K> {
    fn from_iter<I: IntoIterator<Item = (K, Fingerprint)>>(items: I) -> Self {
        let mut tree = BkTree::new();
        for (key, fingerprint) in items {
            tree.insert(fingerprint, key);
        }
        tree
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find_similar;

    /// A tiny deterministic pseudo-random generator (xorshift), so the test
    /// needs no extra crate and gives the same numbers on every run.
    fn random_fingerprints(count: usize, mut seed: u64) -> Vec<(usize, Fingerprint)> {
        (0..count)
            .map(|i| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                (i, Fingerprint::from_i64(seed as i64))
            })
            .collect()
    }

    #[test]
    fn empty_tree_finds_nothing() {
        let tree: BkTree<u64> = BkTree::new();
        assert!(tree.is_empty());
        assert!(tree.find(Fingerprint::from_i64(0), 85).is_empty());
    }

    #[test]
    fn finds_exactly_what_a_linear_scan_finds() {
        // Random fingerprints, plus near-copies of some of them, so there are
        // real matches to find at every threshold.
        let mut items = random_fingerprints(5_000, 0x9E37_79B9_7F4A_7C15);
        let copies: Vec<_> = items
            .iter()
            .take(200)
            .enumerate()
            .map(|(n, &(_, fp))| {
                let flipped_bits = (1_u64 << (n % 64)) | (1_u64 << ((n * 7) % 64));
                (
                    10_000 + n,
                    Fingerprint::from_i64((fp.to_i64() as u64 ^ flipped_bits) as i64),
                )
            })
            .collect();
        items.extend(copies);

        let tree: BkTree<usize> = items.iter().copied().collect();
        assert_eq!(tree.len(), items.len());

        for &(_, query) in items.iter().step_by(97) {
            for threshold in [70, 85, 95, 100] {
                let mut from_tree = tree.find(query, threshold);
                let mut from_scan = find_similar(query, items.iter().copied(), threshold);
                // Equal similarities may come out in a different order.
                from_tree.sort_by_key(|m| (std::cmp::Reverse(m.similarity), m.key));
                from_scan.sort_by_key(|m| (std::cmp::Reverse(m.similarity), m.key));
                assert_eq!(from_tree, from_scan, "threshold {threshold}");
            }
        }
    }

    #[test]
    fn duplicate_fingerprints_are_all_kept() {
        let fp = Fingerprint::from_i64(42);
        let tree: BkTree<u8> = [(1, fp), (2, fp), (3, fp)].into_iter().collect();
        let mut keys: Vec<u8> = tree.find(fp, 100).iter().map(|m| m.key).collect();
        keys.sort();
        assert_eq!(keys, [1, 2, 3]);
    }

    #[test]
    fn a_tight_search_skips_most_of_the_tree() {
        let items = random_fingerprints(10_000, 7);
        let tree: BkTree<usize> = items.iter().copied().collect();
        let visited = tree.comparisons(items[123].1, 95);
        assert!(visited < 10_000 / 4, "visited {visited} of 10000");
    }
}

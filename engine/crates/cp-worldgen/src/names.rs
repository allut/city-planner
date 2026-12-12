//! Invented place names (docs/PLAN.md S3).
//!
//! A name is an invented root, optionally with an English place-name suffix:
//! *Brindlewick*, *Quarnholm*, *Velm*. The roots are pseudo-words, not real
//! names or dictionary words. The space of possible names is small and fixed,
//! so the tests check *every* name the generator can produce against a list of
//! real places, not just the names some seeds happen to draw.

use std::collections::BTreeSet;

use cp_core::SeedRng;

/// The one city this project models. Constant across seeds.
pub const CITY_NAME: &str = "Nimbrook";

pub(crate) const ROOTS: &[&str] = &[
    "Brannick", "Brindle", "Cindle", "Crell", "Drem", "Ebbel", "Elsk", "Eskel", "Fennic", "Firn",
    "Garrow", "Glim", "Grell", "Hask", "Holv", "Ilver", "Istr", "Jorv", "Kesk", "Lorm", "Morv",
    "Nesk", "Nyl", "Orrin", "Oskel", "Pellam", "Prell", "Quarn", "Quill", "Rhosk", "Skarn", "Sorv",
    "Talv", "Tamsk", "Thessel", "Trevel", "Varn", "Velm", "Vossel", "Wendle", "Wexl", "Yarrel",
    "Zarv", "Mirel",
];

pub(crate) const SUFFIXES: &[&str] = &[
    "haven", "mere", "wick", "stead", "holm", "ford", "brook", "moor", "gate", "worth", "dale",
    "crest", "fold", "reach", "hollow", "field", "bury", "ton",
];

pub(crate) const ARTERIAL_TYPES: &[&str] = &["Avenue", "Way", "Parkway"];
pub(crate) const COLLECTOR_TYPES: &[&str] = &["Road", "Street"];
pub(crate) const LOCAL_TYPES: &[&str] = &["Lane", "Row", "Close", "Walk"];

/// Joins a root and a suffix, dropping a doubled letter at the seam
/// ("Velm" + "mere" = "Velmere").
pub(crate) fn join(root: &str, suffix: &str) -> String {
    let mut name = root.to_owned();
    if root.chars().last() == suffix.chars().next() {
        name.pop();
    }
    name.push_str(suffix);
    name
}

/// Draws unique names from one RNG stream.
#[derive(Debug)]
pub struct NameGen {
    rng: SeedRng,
    used: BTreeSet<String>,
}

impl NameGen {
    pub fn new(rng: SeedRng) -> Self {
        Self {
            rng,
            used: BTreeSet::from([CITY_NAME.to_owned()]),
        }
    }

    fn base(&mut self, suffix_chance_pct: u64) -> String {
        let root = *self.rng.pick(ROOTS).expect("ROOTS is non-empty");
        if self.rng.chance(suffix_chance_pct, 100) {
            let suffix = *self.rng.pick(SUFFIXES).expect("SUFFIXES is non-empty");
            join(root, suffix)
        } else {
            root.to_owned()
        }
    }

    /// Claims `candidate` if unused; otherwise numbers it ("Velmere 2").
    fn claim(&mut self, candidate: String) -> String {
        let mut name = candidate.clone();
        let mut n = 2;
        while self.used.contains(&name) {
            name = format!("{candidate} {n}");
            n += 1;
        }
        self.used.insert(name.clone());
        name
    }

    /// Draws until it finds an unused name (bounded), then numbers as a fallback.
    fn fresh(&mut self, make: impl Fn(&mut Self) -> String) -> String {
        for _ in 0..64 {
            let candidate = make(self);
            if !self.used.contains(&candidate) {
                return self.claim(candidate);
            }
        }
        let candidate = make(self);
        self.claim(candidate)
    }

    /// A place name for a district or neighbourhood: always root + suffix.
    pub fn place(&mut self) -> String {
        self.fresh(|g| g.base(100))
    }

    /// A street name with a type word for its class ("Quarnholm Avenue").
    pub fn street(&mut self, types: &[&str]) -> String {
        self.fresh(|g| {
            let base = g.base(50);
            let kind = *g.rng.pick(types).expect("street types are non-empty");
            format!("{base} {kind}")
        })
    }

    /// A name built around a fixed part ("{base} School").
    pub fn with_suffix(&mut self, suffix: &str) -> String {
        self.fresh(|g| format!("{} {suffix}", g.base(50)))
    }

    /// Reserves an exact name, numbering it if it is already taken.
    pub fn exact(&mut self, name: String) -> String {
        self.claim(name)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use cp_core::Seed;

    use super::*;

    const DENYLIST: &str = include_str!("real_places_denylist.txt");

    fn denylist() -> BTreeSet<String> {
        DENYLIST
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(str::to_lowercase)
            .collect()
    }

    /// Every base name the generator can produce: roots alone and root + suffix.
    fn every_base() -> Vec<String> {
        let mut all: Vec<String> = ROOTS.iter().map(|r| (*r).to_owned()).collect();
        for root in ROOTS {
            for suffix in SUFFIXES {
                all.push(join(root, suffix));
            }
        }
        all
    }

    #[test]
    fn denylist_is_substantial() {
        assert!(denylist().len() >= 300, "the denylist lost entries");
    }

    #[test]
    fn no_possible_name_is_a_listed_real_place() {
        let deny = denylist();
        let mut hits = Vec::new();
        for base in every_base() {
            let lower = base.to_lowercase();
            if deny.contains(&lower) {
                hits.push(base.clone());
            }
            // Also as a street: "Quill Street" must not be a famous real street.
            for kind in ARTERIAL_TYPES
                .iter()
                .chain(COLLECTOR_TYPES)
                .chain(LOCAL_TYPES)
            {
                let street = format!("{lower} {}", kind.to_lowercase());
                if deny.contains(&street) {
                    hits.push(street);
                }
            }
        }
        assert!(hits.is_empty(), "names that match real places: {hits:?}");
    }

    #[test]
    fn the_city_name_is_not_a_listed_real_place() {
        assert!(!denylist().contains(&CITY_NAME.to_lowercase()));
    }

    #[test]
    fn roots_are_unique_and_suffixes_are_lowercase() {
        let roots: BTreeSet<_> = ROOTS.iter().collect();
        assert_eq!(roots.len(), ROOTS.len());
        assert!(
            SUFFIXES
                .iter()
                .all(|s| s.chars().all(|c| c.is_ascii_lowercase()))
        );
    }

    #[test]
    fn join_drops_a_doubled_letter() {
        assert_eq!(join("Velm", "mere"), "Velmere");
        assert_eq!(join("Brindle", "wick"), "Brindlewick");
    }

    #[test]
    fn names_are_unique_and_never_the_city() {
        let mut g = NameGen::new(SeedRng::stream(Seed::new(1).unwrap(), "test/names"));
        let mut seen = BTreeSet::new();
        for _ in 0..500 {
            let name = g.place();
            assert_ne!(name, CITY_NAME);
            assert!(seen.insert(name.clone()), "duplicate {name}");
        }
        // Past the 792 combinations, numbering keeps names unique.
        for _ in 0..500 {
            assert!(seen.insert(g.place()));
        }
    }
}

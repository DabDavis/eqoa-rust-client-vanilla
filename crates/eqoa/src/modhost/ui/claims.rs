//! The game's health reading (`HealthSnapshot`), the per-VM `InstanceToken` and the shared claims registry that keeps
//! the game's health bar held while any mod's claim stands.
//!
//! - `HealthBarClaimsRegistry` manages multi-VM health bar suppression claims keyed by `(InstanceToken, owner_label)`.
//! - Omission of an owner label maps to a per-VM anonymous owner label.
//! - Bounds: max 128 bytes per owner label, max 32 distinct owner labels per VM instance.
//! - A nonpositive `max_hp` is treated as unavailable (0 / 0; never a fabricated maxHP of 1).
//! - No real client fields are read in this module (the app supplies the snapshot).

use std::{
    collections::{HashMap, HashSet},
    sync::atomic::{AtomicU64, Ordering},
};

pub const MAX_OWNER_LABEL_BYTES: usize = 128;
pub const MAX_OWNERS_PER_VM: usize = 32;
pub const ANONYMOUS_OWNER: &str = "(anonymous)";

/// Owned snapshot of player health and HUD readiness for the active frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HealthSnapshot {
    pub available: bool,
    pub current_hp: i32,
    pub max_hp: i32,
}

impl HealthSnapshot {
    /// Creates a snapshot. If `max_hp <= 0`, availability is forced to false.
    pub fn new(available: bool, current_hp: i32, max_hp: i32) -> Self {
        if max_hp <= 0 {
            Self {
                available: false,
                current_hp: 0,
                max_hp: 0,
            }
        } else {
            Self {
                available,
                current_hp,
                max_hp,
            }
        }
    }

    /// Unavailable snapshot representation (logged out or unready).
    pub fn unavailable() -> Self {
        Self {
            available: false,
            current_hp: 0,
            max_hp: 0,
        }
    }

    /// True only when available and max_hp > 0.
    #[inline]
    pub fn is_available(&self) -> bool {
        self.available && self.max_hp > 0
    }

    /// Effective current HP: 0 when unavailable or max_hp <= 0.
    #[inline]
    pub fn current_hp(&self) -> i32 {
        if self.is_available() {
            self.current_hp
        } else {
            0
        }
    }

    /// Effective max HP: 0 when unavailable or max_hp <= 0.
    #[inline]
    pub fn max_hp(&self) -> i32 {
        if self.is_available() { self.max_hp } else { 0 }
    }
}

/// Unique instance token representing a single VM lifecycle.
///
/// Tokens are monotonically increasing and never reused across reloads or VM recreation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InstanceToken(pub u64);

/// Error returned when the monotonic instance token counter is exhausted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenExhaustionError;

impl std::fmt::Display for TokenExhaustionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "instance token counter exhausted (u64::MAX reached)")
    }
}

impl std::error::Error for TokenExhaustionError {}

impl InstanceToken {
    /// Generates a strictly unique, monotonically increasing instance token.
    ///
    /// Rejects counter wrap-around at `u64::MAX` with a clear allocation error.
    pub fn next() -> Result<Self, TokenExhaustionError> {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let mut current = NEXT_ID.load(Ordering::Relaxed);
        loop {
            if current == u64::MAX {
                return Err(TokenExhaustionError);
            }
            let next = current + 1;
            match NEXT_ID.compare_exchange_weak(current, next, Ordering::SeqCst, Ordering::Relaxed)
            {
                Ok(val) => return Ok(Self(val)),
                Err(actual) => current = actual,
            }
        }
    }
}

/// Shared registry tracking HUD health bar suppression claims across VM instances.
#[derive(Default, Debug)]
pub struct HealthBarClaimsRegistry {
    claims: HashMap<InstanceToken, HashSet<String>>,
}

impl HealthBarClaimsRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// True if any active VM holds at least one health bar suppression claim.
    pub fn is_hidden(&self) -> bool {
        self.claims.values().any(|set| !set.is_empty())
    }

    /// Releases all claims associated with a given VM instance (e.g. on disable, reload, eject, or fault).
    pub fn release_instance(&mut self, token: InstanceToken) {
        self.claims.remove(&token);
    }

    /// Records a health bar suppression claim.
    ///
    /// - Returns `Ok(false)` if `hud_available` is false without recording a claim.
    /// - Returns `Ok(true)` idempotently if `hud_available` is true.
    /// - Rejects oversized labels (> 128 bytes) or exceeding quota (> 32 distinct labels per VM).
    pub fn disable(
        &mut self,
        token: InstanceToken,
        owner: Option<&str>,
        hud_available: bool,
    ) -> mlua::Result<bool> {
        if !hud_available {
            return Ok(false);
        }

        let label = owner.unwrap_or(ANONYMOUS_OWNER);
        if label.len() > MAX_OWNER_LABEL_BYTES {
            return Err(mlua::Error::runtime(format!(
                "owner label exceeds {} bytes limit",
                MAX_OWNER_LABEL_BYTES
            )));
        }

        let set = self.claims.entry(token).or_default();
        if !set.contains(label) {
            if set.len() >= MAX_OWNERS_PER_VM {
                return Err(mlua::Error::runtime(format!(
                    "VM owner claims limit exceeded (max {})",
                    MAX_OWNERS_PER_VM
                )));
            }
            set.insert(label.to_string());
        }
        Ok(true)
    }

    /// Releases an owner claim for a specific VM instance.
    ///
    /// Only releases this token's own claim and returns `true` even if HUD is unavailable
    /// or no claim was previously held (native cleanup adaptation).
    pub fn enable(&mut self, token: InstanceToken, owner: Option<&str>) -> bool {
        let label = owner.unwrap_or(ANONYMOUS_OWNER);
        if let Some(set) = self.claims.get_mut(&token) {
            set.remove(label);
            if set.is_empty() {
                self.claims.remove(&token);
            }
        }
        true
    }

    /// Returns the number of distinct active claims for a given VM instance.
    pub fn claims_count_for_instance(&self, token: InstanceToken) -> usize {
        self.claims.get(&token).map_or(0, |set| set.len())
    }

    /// Returns the total number of active claims across all instances.
    pub fn total_claims_count(&self) -> usize {
        self.claims.values().map(|set| set.len()).sum()
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    /// The registry's rules, tested on the registry itself (they were tested through the legacy UI adapter
    /// until the layer left): an unavailable HUD records nothing, a claim is idempotent and released by its owner or its
    /// instance, labels and owners per VM are bounded, and one VM's claim is not another's. Control: each bound is exact.
    #[test]
    fn the_claims_registry_records_bounds_and_releases_claims() {
        let (a, b) = (InstanceToken::next().unwrap(), InstanceToken::next().unwrap());
        let mut r = HealthBarClaimsRegistry::new();
        assert_eq!(r.disable(a, Some("x"), false).unwrap(), false);
        assert!(!r.is_hidden(), "an unavailable HUD records no claim");
        assert!(r.disable(a, Some("x"), true).unwrap() && r.disable(a, Some("x"), true).unwrap());
        assert_eq!(r.claims_count_for_instance(a), 1, "the same owner twice is one claim");
        assert!(r.disable(b, None, true).unwrap());
        assert_eq!(r.total_claims_count(), 2);
        assert!(r.enable(a, Some("x")) && r.is_hidden(), "the other VM's claim stands");
        assert!(r.enable(a, Some("never held")), "releasing what was not held is not an error");
        r.release_instance(b);
        assert!(!r.is_hidden(), "a released instance holds nothing");
        // bounds
        assert!(r.disable(a, Some(&"y".repeat(MAX_OWNER_LABEL_BYTES)), true).is_ok());
        assert!(r.disable(a, Some(&"y".repeat(MAX_OWNER_LABEL_BYTES + 1)), true).is_err(), "label one byte over");
        r.release_instance(a);
        for i in 0..MAX_OWNERS_PER_VM {
            assert!(r.disable(a, Some(&format!("o{i}")), true).is_ok());
        }
        assert!(r.disable(a, Some("one too many"), true).is_err(), "owner quota");
        assert!(r.disable(a, Some("o0"), true).is_ok(), "an owner already held is not a new owner");
        assert!(r.disable(b, Some("one too many"), true).is_ok(), "the quota is per VM");
    }

    /// Tokens are strictly increasing and never reused.
    #[test]
    fn instance_tokens_are_strictly_increasing() {
        let mut last = InstanceToken::next().unwrap();
        for _ in 0..100 {
            let next = InstanceToken::next().unwrap();
            assert!(next > last);
            last = next;
        }
    }

    /// The health reading: a nonpositive maximum is unavailable (0 / 0), never a made-up 1.
    #[test]
    fn a_nonpositive_max_hp_is_unavailable() {
        let s = HealthSnapshot::new(true, 50, 0);
        assert!(!s.is_available() && s.current_hp() == 0 && s.max_hp() == 0);
        let s = HealthSnapshot::new(true, 50, 100);
        assert!(s.is_available() && s.current_hp() == 50 && s.max_hp() == 100);
        assert!(!HealthSnapshot::unavailable().is_available());
    }
}

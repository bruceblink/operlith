//! Deterministic contract model; not a kernel simulator.
#[derive(Debug, Clone, Default)]
pub struct Recovery {
    pub admission_closed: bool,
    pub kill_ok: bool,
    pub subtree_empty: bool,
    pub all_children_reaped: bool,
    pub custody_lost: bool,
    pub observation_failed: bool,
}
impl Recovery {
    pub fn recovered(&self) -> bool {
        self.admission_closed
            && self.kill_ok
            && self.subtree_empty
            && self.all_children_reaped
            && !self.observation_failed
    }
    pub fn may_reauthorize(&self) -> bool {
        self.recovered() && !self.custody_lost
    }
}
pub fn populated(s: &str) -> Result<bool, &'static str> {
    let mut found = None;
    for line in s.lines() {
        let mut it = line.split_whitespace();
        if it.next() == Some("populated") {
            if found.is_some() {
                return Err("duplicate populated");
            }
            found = match (it.next(), it.next()) {
                (Some("0"), None) => Some(false),
                (Some("1"), None) => Some(true),
                _ => return Err("malformed populated"),
            };
        }
    }
    found.ok_or("missing populated")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_evidence_combinations() {
        for bits in 0u8..64 {
            let r = Recovery {
                admission_closed: bits & 1 != 0,
                kill_ok: bits & 2 != 0,
                subtree_empty: bits & 4 != 0,
                all_children_reaped: bits & 8 != 0,
                custody_lost: bits & 16 != 0,
                observation_failed: bits & 32 != 0,
            };
            assert_eq!(r.recovered(), matches!(bits, 15 | 31));
            assert_eq!(r.may_reauthorize(), bits == 15);
        }
    }
    #[test]
    fn root_empty_is_not_subtree_empty() {
        assert_eq!(populated("populated 1\nfrozen 0\n"), Ok(true));
        let r = Recovery {
            admission_closed: true,
            kill_ok: true,
            all_children_reaped: true,
            ..Default::default()
        };
        assert!(!r.recovered());
    }
    #[test]
    fn parser_fail_closed() {
        for bad in [
            "",
            "frozen 0",
            "populated 2",
            "populated 0 x",
            "populated 0\npopulated 1",
        ] {
            assert!(populated(bad).is_err());
        }
        assert_eq!(populated("frozen 0\npopulated 0\n"), Ok(false));
    }
    #[test]
    fn cancellation_orderings() {
        // Model three possible linearizations of a single fork relative to close/kill.
        for fork_at in 0..3 {
            let mut live = 1;
            let mut closed = false;
            for step in 0..3 {
                if step == 0 {
                    if fork_at == step {
                        live += 1;
                    }
                    closed = true;
                } else if step == 1 {
                    if fork_at == step {
                        live += 1;
                    }
                    assert!(live > 0);
                    live = 0; // contract abstraction of successful recursive kill
                } else if fork_at == step && !closed {
                    live += 1;
                }
            }
            assert_eq!(live, 0);
        }
    }
    #[test]
    fn no_reauthorization_after_custody_loss() {
        let mut r = Recovery {
            admission_closed: true,
            kill_ok: true,
            subtree_empty: true,
            all_children_reaped: true,
            ..Default::default()
        };
        assert!(r.may_reauthorize());
        r.custody_lost = true;
        assert!(r.recovered());
        assert!(!r.may_reauthorize());
    }
}

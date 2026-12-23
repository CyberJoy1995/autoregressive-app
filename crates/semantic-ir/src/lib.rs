//! Zero-human-convenience Typed Semantic Graph IR for Autoregressive Applications.
//! Enforces explicit domain semantics (Money<Currency, MinorUnit>, LocalDate, TimeRange, UnknownOr<T>),
//! single-node structured type diagnostics, and non-Turing-complete L0/L1/L2 capability tiers.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Currency {
    Cny,
    Usd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MinorUnit {
    Fen,
    Yuan,
    Cent,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SemanticType {
    Bool,
    UInt { min: u64, max: u64 },
    String,
    LocalDate,
    Instant,
    TimeRange,
    Money { currency: Currency, unit: MinorUnit },
    Enum(Vec<String>),
    EntityRef(String),
    UnknownOr(Box<SemanticType>),
}

/// Strictly typed half-open time interval [start_min, end_min) following RFC 5545 §3.6.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeRange {
    start_min: u32,
    end_min: u32,
}

impl TimeRange {
    pub fn new(start_min: u32, end_min: u32) -> Result<Self, String> {
        if start_min >= end_min {
            return Err(format!(
                "INVALID_TIME_RANGE: start_min ({start_min}) must be strictly less than end_min ({end_min})"
            ));
        }
        Ok(Self { start_min, end_min })
    }

    pub fn start_min(&self) -> u32 {
        self.start_min
    }

    pub fn end_min(&self) -> u32 {
        self.end_min
    }

    /// Half-open overlap check: [16:00, 17:00) and [17:00, 18:00) do NOT overlap.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_min < other.end_min && other.start_min < self.end_min
    }

    pub fn satisfies_travel_buffer(&self, next: &Self, travel_min: u32) -> bool {
        self.end_min.saturating_add(travel_min) <= next.start_min
    }
}

/// Explicitly distinguishes known values from unknown legacy facts (never fabricates dates).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnknownOr<T> {
    Unknown,
    Known(T),
}

/// Capability tiers enforcing non-Turing-complete execution boundaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CapabilityTier {
    /// Read-only queries, filtering, aggregation, view binding.
    L0,
    /// Pure functions, finite state machines, stratified bounded Datalog.
    L1,
    /// State-mutating transactions, migrations, host-authorized side effects.
    L2,
}

/// Bitmask capabilities granted exclusively by the trusted host runtime.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapabilitySet(u64);

impl CapabilitySet {
    pub const READ_CORE: u64 = 1 << 0;
    pub const APPEND_FACT: u64 = 1 << 1;
    pub const EVOLVE_SCHEMA: u64 = 1 << 2;
    pub const SCHEDULE_LOCAL_REMINDER: u64 = 1 << 3;
    pub const DELETE_ALL_EVENTS: u64 = 1 << 60; // Never granted to AI evolution bundles

    pub fn new(mask: u64) -> Self {
        Self(mask)
    }

    pub fn mask(&self) -> u64 {
        self.0
    }

    /// Mirrors Rattle contract `capability_subset_allowed`.
    pub fn allows(&self, requested: CapabilitySet) -> bool {
        (requested.0 & !self.0) == 0
    }
}

/// Prefix Expression AST (no infix ambiguity, no syntax sugar).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    BoolLit(bool),
    MoneyLit { amount: u64, currency: Currency, unit: MinorUnit },
    DateLit(String),
    EnumLit(String),
    TodayLocal,
    Field(String),
    Eq(Box<Expr>, Box<Expr>),
    Lt(Box<Expr>, Box<Expr>),
    Lte(Box<Expr>, Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    And(Vec<Expr>),
}

/// Single-node structured diagnostic enabling 1-node automated AI repair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeError {
    pub path: String,
    pub code: &'static str,
    pub expected: String,
    pub actual: String,
}

pub fn check_expr(
    expr: &Expr,
    env: &BTreeMap<String, SemanticType>,
    path: &str,
) -> Result<SemanticType, TypeError> {
    match expr {
        Expr::BoolLit(_) => Ok(SemanticType::Bool),
        Expr::MoneyLit { currency, unit, .. } => Ok(SemanticType::Money {
            currency: *currency,
            unit: *unit,
        }),
        Expr::DateLit(_) | Expr::TodayLocal => Ok(SemanticType::LocalDate),
        Expr::EnumLit(v) => Ok(SemanticType::Enum(vec![v.clone()])),
        Expr::Field(id) => env.get(id).cloned().ok_or_else(|| TypeError {
            path: path.to_string(),
            code: "UNKNOWN_FIELD",
            expected: "registered field id".to_string(),
            actual: id.clone(),
        }),
        Expr::Add(a, b) => {
            let ta = check_expr(a, env, &format!("{path}/add/0"))?;
            let tb = check_expr(b, env, &format!("{path}/add/1"))?;
            match (&ta, &tb) {
                (
                    SemanticType::Money { currency: c1, unit: u1 },
                    SemanticType::Money { currency: c2, unit: u2 },
                ) if c1 == c2 && u1 == u2 => Ok(ta),
                (SemanticType::Money { .. }, _) => Err(TypeError {
                    path: format!("{path}/add/1"),
                    code: "UNIT_OR_CURRENCY_MISMATCH",
                    expected: format!("{ta:?}"),
                    actual: format!("{tb:?}"),
                }),
                _ => Err(TypeError {
                    path: format!("{path}/add"),
                    code: "INVALID_ADD_OPERAND",
                    expected: "matching Money<Currency, MinorUnit>".to_string(),
                    actual: format!("{ta:?} + {tb:?}"),
                }),
            }
        }
        Expr::Eq(a, b) => {
            let ta = check_expr(a, env, &format!("{path}/eq/0"))?;
            let tb = check_expr(b, env, &format!("{path}/eq/1"))?;
            let enum_match = match (&ta, &tb) {
                (SemanticType::Enum(allowed), SemanticType::Enum(vals)) => {
                    vals.iter().all(|v| allowed.contains(v))
                }
                _ => ta == tb,
            };
            if enum_match {
                Ok(SemanticType::Bool)
            } else {
                Err(TypeError {
                    path: format!("{path}/eq/1"),
                    code: "TYPE_MISMATCH",
                    expected: format!("{ta:?}"),
                    actual: format!("{tb:?}"),
                })
            }
        }
        Expr::Lt(a, b) | Expr::Lte(a, b) => {
            let ta = check_expr(a, env, &format!("{path}/cmp/0"))?;
            let tb = check_expr(b, env, &format!("{path}/cmp/1"))?;
            let ordered = matches!(
                (&ta, &tb),
                (SemanticType::LocalDate, SemanticType::LocalDate)
                    | (SemanticType::Instant, SemanticType::Instant)
            ) || match (&ta, &tb) {
                (
                    SemanticType::Money { currency: c1, unit: u1 },
                    SemanticType::Money { currency: c2, unit: u2 },
                ) => c1 == c2 && u1 == u2,
                _ => false,
            };
            if ordered {
                Ok(SemanticType::Bool)
            } else {
                Err(TypeError {
                    path: format!("{path}/cmp/1"),
                    code: "TYPE_MISMATCH",
                    expected: format!("comparable with {ta:?}"),
                    actual: format!("{tb:?}"),
                })
            }
        }
        Expr::And(items) => {
            for (idx, item) in items.iter().enumerate() {
                let ti = check_expr(item, env, &format!("{path}/and/{idx}"))?;
                if ti != SemanticType::Bool {
                    return Err(TypeError {
                        path: format!("{path}/and/{idx}"),
                        code: "TYPE_MISMATCH",
                        expected: "Bool".to_string(),
                        actual: format!("{ti:?}"),
                    });
                }
            }
            Ok(SemanticType::Bool)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_yuan_plus_fen_unit_mismatch() {
        let mut env = BTreeMap::new();
        env.insert(
            "fld_paid".to_string(),
            SemanticType::Money { currency: Currency::Cny, unit: MinorUnit::Fen },
        );
        let bad = Expr::Add(
            Box::new(Expr::Field("fld_paid".to_string())),
            Box::new(Expr::MoneyLit { amount: 2000, currency: Currency::Cny, unit: MinorUnit::Yuan }),
        );
        let err = check_expr(&bad, &env, "/rule/0").unwrap_err();
        assert_eq!(err.code, "UNIT_OR_CURRENCY_MISMATCH");
        assert_eq!(err.path, "/rule/0/add/1");
    }

    #[test]
    fn rejects_enum_compared_to_local_date() {
        let mut env = BTreeMap::new();
        env.insert(
            "fld_status".to_string(),
            SemanticType::Enum(vec!["open".into(), "paid".into()]),
        );
        let bad = Expr::Lt(
            Box::new(Expr::Field("fld_status".to_string())),
            Box::new(Expr::TodayLocal),
        );
        let err = check_expr(&bad, &env, "/query/0").unwrap_err();
        assert_eq!(err.code, "TYPE_MISMATCH");
        assert_eq!(err.path, "/query/0/cmp/1");
    }

    #[test]
    fn rfc5545_half_open_adjacent_intervals_do_not_overlap() {
        let a = TimeRange::new(16 * 60, 17 * 60).unwrap();
        let b = TimeRange::new(17 * 60, 18 * 60).unwrap();
        let c = TimeRange::new(16 * 60 + 30, 17 * 60 + 30).unwrap();
        assert!(!a.overlaps(&b));
        assert!(a.overlaps(&c));
        assert!(a.satisfies_travel_buffer(&b, 0));
        assert!(!a.satisfies_travel_buffer(&b, 15));
    }

    #[test]
    fn capability_subset_blocks_privilege_escalation() {
        let host = CapabilitySet::new(CapabilitySet::READ_CORE | CapabilitySet::APPEND_FACT);
        let ok = CapabilitySet::new(CapabilitySet::APPEND_FACT);
        let evil = CapabilitySet::new(CapabilitySet::APPEND_FACT | CapabilitySet::DELETE_ALL_EVENTS);
        assert!(host.allows(ok));
        assert!(!host.allows(evil));
    }
}

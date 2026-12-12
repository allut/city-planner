//! The zoning-rules language.
//!
//! Rules read like planning statements:
//!
//! ```text
//! rule hospital_access "Every home within 15 minutes of a hospital"
//!   every zone where use = residential
//!   must reach hospital within 15 min by any mode
//! ```
//!
//! [`compile`] lexes, parses and type-checks a rule file into [`Rule`]s,
//! reporting every problem with its position and, where it can, a fix.
//! [`check`] then runs the rules that compiled against a world and its
//! derived state. Nothing here panics on any input: a broken rule is reported
//! and skipped, and the rest still run.

pub mod ast;
pub mod check;
pub mod diag;
pub mod eval;
pub mod ir;
pub mod lexer;
pub mod parser;

#[cfg(test)]
mod tests;

use cp_core::Fingerprint;
use cp_sim::DerivedState;
use cp_world::World;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use diag::{Diagnostic, Level, SourceRange};
pub use eval::{EntityRef, Failure, RuleReport, Share};
pub use ir::{EntityKind, Quantifier, Quantity, Rule, Subject};

/// Nimbrook's default rule pack: the statements in docs/PLAN.md §5.
pub const DEFAULT_RULES: &str = include_str!("../../../../shared/rules/nimbrook-default.cpr");

/// Longest rule file accepted, in bytes.
pub const MAX_SOURCE_BYTES: usize = 64 * 1024;

/// Compiles a rule file. Rules with errors are left out; the rest are returned.
pub fn compile(source: &str) -> (Vec<Rule>, Vec<Diagnostic>) {
    let mut problems = Vec::new();
    if source.len() > MAX_SOURCE_BYTES {
        problems.push(diag::Problem::error(
            diag::Span::new(0, 0),
            format!("rule files are limited to {} KiB", MAX_SOURCE_BYTES / 1024),
        ));
        return (Vec::new(), finish(source, problems));
    }
    let tokens = lexer::lex(source, &mut problems);
    let asts = parser::parse(&tokens, &mut problems);
    let rules = check::check_rules(&asts, &mut problems);
    (rules, finish(source, problems))
}

fn finish(source: &str, problems: Vec<diag::Problem>) -> Vec<Diagnostic> {
    let mut diagnostics: Vec<Diagnostic> = problems
        .into_iter()
        .map(|p| p.into_diagnostic(source))
        .collect();
    diagnostics.sort_by(|a, b| {
        (a.range.from, a.range.to, &a.message).cmp(&(b.range.from, b.range.to, &b.message))
    });
    diagnostics
}

/// Totals across a rule file's reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CheckSummary {
    /// Rules that compiled and ran.
    pub rules: u32,
    pub passing: u32,
    /// Hard rules that fail: each is a violation the engine must resolve.
    pub hard_failing: u32,
    pub soft_failing: u32,
}

/// The result of checking a rule file against a world.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RuleCheck {
    /// Problems in the rule file, in source order.
    pub diagnostics: Vec<Diagnostic>,
    /// One report per rule that compiled, in file order.
    pub reports: Vec<RuleReport>,
    pub summary: CheckSummary,
    /// Fingerprint of the world the rules ran against.
    pub world: Fingerprint,
    /// Fingerprint of `reports`: the same rules on the same world give the
    /// same fingerprint on every machine.
    pub fingerprint: Fingerprint,
    /// Always true: the world is made up (docs/PLAN.md S3).
    pub synthetic: bool,
}

/// Compiles `source` and runs it against a world and its derived state.
pub fn check(
    source: &str,
    world: &World,
    world_fingerprint: Fingerprint,
    derived: &DerivedState,
) -> RuleCheck {
    let (rules, diagnostics) = compile(source);
    let reports: Vec<RuleReport> = rules
        .iter()
        .map(|r| eval::evaluate(r, world, derived))
        .collect();
    let count = |f: &dyn Fn(&RuleReport) -> bool| {
        u32::try_from(reports.iter().filter(|r| f(r)).count()).unwrap_or(u32::MAX)
    };
    let summary = CheckSummary {
        rules: count(&|_| true),
        passing: count(&|r| r.passed),
        hard_failing: count(&|r| !r.passed && !r.soft),
        soft_failing: count(&|r| !r.passed && r.soft),
    };
    RuleCheck {
        fingerprint: Fingerprint::of(&reports),
        diagnostics,
        reports,
        summary,
        world: world_fingerprint,
        synthetic: cp_core::SYNTHETIC,
    }
}

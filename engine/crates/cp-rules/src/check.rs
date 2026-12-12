//! Resolves names and checks types, turning the syntax tree into rules that
//! can run. Reports every problem in a rule it can find, not just the first.

use std::collections::BTreeSet;

use crate::ast::{
    BinOp, Expr, ModesAst, PredicateAst, QuantifierAst, RuleAst, SeverityAst, Spanned,
};
use crate::diag::{Problem, Span, did_you_mean};
use crate::ir::{
    AttrInfo, Const, EntityKind, EnumVal, FACILITY_WORDS, MODE_WORDS, Predicate, Quantifier,
    Quantity, Rule, Subject, TExpr, Ty, attributes,
};

/// An exact decimal: `mantissa / 10^scale`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decimal {
    pub mantissa: u128,
    pub scale: u32,
}

/// Parses a number as written (digits, optionally `.` digits), exactly.
pub fn decimal(text: &str) -> Option<Decimal> {
    let (whole, frac) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty() || whole.len() + frac.len() > 30 {
        return None;
    }
    let digits = format!("{whole}{frac}");
    let mantissa = digits.parse::<u128>().ok()?;
    Some(Decimal {
        mantissa,
        scale: u32::try_from(frac.len()).ok()?,
    })
}

fn to_f64(text: &str) -> f64 {
    // Rust's float parsing is correctly rounded, so identical on every platform.
    text.parse::<f64>().unwrap_or(f64::NAN)
}

/// Deciseconds per unit.
fn unit_ds(unit: &str) -> u128 {
    match unit {
        "s" | "sec" | "secs" | "second" | "seconds" => 10,
        "h" | "hr" | "hour" | "hours" => 36_000,
        _ => 600,
    }
}

/// A time as exact whole deciseconds, or a problem saying why not.
fn duration_ds(number: &str, unit: &Spanned<String>, span: Span) -> Result<u32, Problem> {
    let d = decimal(number).ok_or_else(|| Problem::error(span, "this time is too large"))?;
    let total = d
        .mantissa
        .checked_mul(unit_ds(&unit.value))
        .ok_or_else(|| Problem::error(span, "this time is too large"))?;
    let divisor = 10u128
        .checked_pow(d.scale)
        .ok_or_else(|| Problem::error(span, "this time is too precise"))?;
    if total % divisor != 0 {
        return Err(
            Problem::error(span, "times are counted in tenths of a second")
                .with_help("round the time to a tenth of a second"),
        );
    }
    u32::try_from(total / divisor)
        .ok()
        .filter(|&ds| ds < u32::MAX)
        .ok_or_else(|| Problem::error(span, "this time is too large"))
}

pub fn check_rules(asts: &[RuleAst], problems: &mut Vec<Problem>) -> Vec<Rule> {
    let mut names = BTreeSet::new();
    let mut rules = Vec::new();
    for ast in asts {
        let before = problems.len();
        if !names.insert(ast.name.value.clone()) {
            problems.push(
                Problem::error(
                    ast.name.span,
                    format!("there is already a rule called `{}`", ast.name.value),
                )
                .with_help("give each rule its own name"),
            );
        }
        let rule = Checker {
            source_rule: ast,
            problems,
            reads: BTreeSet::new(),
            entity: EntityKind::Zone,
        }
        .rule();
        let errors = problems[before..]
            .iter()
            .any(|p| p.level == crate::diag::Level::Error);
        if let Some(rule) = rule
            && !errors
        {
            rules.push(rule);
        }
    }
    rules
}

struct Checker<'a> {
    source_rule: &'a RuleAst,
    problems: &'a mut Vec<Problem>,
    reads: BTreeSet<Quantity>,
    entity: EntityKind,
}

impl Checker<'_> {
    fn error(&mut self, problem: Problem) {
        self.problems.push(problem);
    }

    fn rule(mut self) -> Option<Rule> {
        let ast = self.source_rule;
        let (soft, weight) = match &ast.severity {
            SeverityAst::Default | SeverityAst::Hard(_) => (false, 1.0),
            SeverityAst::Soft { weight: None, .. } => (true, 1.0),
            SeverityAst::Soft {
                weight: Some(w), ..
            } => {
                let value = to_f64(&w.value);
                if !(value > 0.0 && value.is_finite()) {
                    self.error(Problem::error(
                        w.span,
                        "a soft rule's weight must be above 0",
                    ));
                }
                (true, value)
            }
        };

        let subject = Subject::WORDS
            .iter()
            .find(|(word, _)| *word == ast.subject.value)
            .map(|&(_, s)| s);
        let Some(subject) = subject else {
            let problem = Problem::error(
                ast.subject.span,
                format!("a rule cannot check `{}`", ast.subject.value),
            );
            let help = did_you_mean(&ast.subject.value, Subject::WORDS.iter().map(|(w, _)| *w))
                .map_or_else(
                    || "rules check zones, roads, hubs, lines, stops, facilities, residents or jobs".to_string(),
                    |s| format!("did you mean `{s}`?"),
                );
            self.error(problem.with_help(help));
            return None;
        };
        self.entity = subject.entity();

        let quantifier = match &ast.quantifier.value {
            QuantifierAst::Every => Quantifier::Every,
            QuantifierAst::No => Quantifier::No,
            QuantifierAst::AtLeast(p) => match decimal(&p.value) {
                Some(d) if d.scale <= 1 => {
                    let tenths = d.mantissa * if d.scale == 0 { 10 } else { 1 };
                    if tenths > 1000 {
                        self.error(Problem::error(p.span, "a share cannot be more than 100%"));
                    }
                    Quantifier::AtLeast {
                        tenths: u32::try_from(tenths.min(1000)).unwrap_or(1000),
                    }
                }
                _ => {
                    self.error(
                        Problem::error(p.span, "use at most one decimal place in a percentage")
                            .with_help("for example `97.5%`"),
                    );
                    Quantifier::AtLeast { tenths: 1000 }
                }
            },
        };
        if subject.is_weighted() && !matches!(quantifier, Quantifier::AtLeast { .. }) {
            self.error(
                Problem::error(
                    ast.subject.span,
                    format!(
                        "`{}` can only be counted with `at least N% of`",
                        ast.subject.value
                    ),
                )
                .with_help(format!(
                    "write `at least 95% of {}`, or check `every zone` instead",
                    ast.subject.value
                )),
            );
        }
        let verb_ok = match quantifier {
            Quantifier::No => ast.verb.value == "may",
            _ => ast.verb.value == "must",
        };
        if !verb_ok {
            let (wanted, why) = if quantifier == Quantifier::No {
                ("may", "`no … may` says what must not happen")
            } else {
                ("must", "`every` and `at least` rules say what `must` hold")
            };
            self.error(
                Problem::error(ast.verb.span, format!("write `{wanted}` here")).with_help(why),
            );
        }

        let filter = ast
            .filter
            .as_ref()
            .and_then(|f| self.condition(f, "the `where` condition"));

        let (predicate, observed_label, limit_label, unit) = match &ast.predicate {
            PredicateAst::Reach {
                facility,
                within,
                modes,
            } => {
                if self.entity != EntityKind::Zone {
                    self.error(
                        Problem::error(
                            ast.subject.span,
                            "only zones, residents and jobs can `reach` facilities",
                        )
                        .with_help(
                            "check this with `have`, for example `must have peak_load <= capacity`",
                        ),
                    );
                }
                let kind = FACILITY_WORDS
                    .iter()
                    .find(|(w, _)| *w == facility.value)
                    .map(|&(_, k)| k);
                if kind.is_none() {
                    let help =
                        did_you_mean(&facility.value, FACILITY_WORDS.iter().map(|(w, _)| *w))
                            .map_or_else(
                                || {
                                    "facilities are hospital, school, fire_station and park"
                                        .to_string()
                                },
                                |s| format!("did you mean `{s}`?"),
                            );
                    self.error(
                        Problem::error(
                            facility.span,
                            format!("unknown facility `{}`", facility.value),
                        )
                        .with_help(help),
                    );
                }
                let limit = match duration_ds(&within.value.number, &within.value.unit, within.span)
                {
                    Ok(ds) => ds,
                    Err(p) => {
                        self.error(p);
                        0
                    }
                };
                let modes = self.modes(modes);
                let kind = kind?;
                for &mode in &modes {
                    self.reads.insert(Quantity::Access {
                        facility: kind,
                        mode,
                    });
                }
                let how = modes
                    .iter()
                    .map(|m| match m {
                        cp_sim::Mode::Walk => "walk",
                        cp_sim::Mode::Car => "car",
                        cp_sim::Mode::Transit => "transit",
                    })
                    .collect::<Vec<_>>()
                    .join(" or ");
                (
                    Predicate::Reach {
                        facility: kind,
                        modes,
                        limit_ds: limit,
                    },
                    Some(format!(
                        "minutes to the nearest {} by {how}",
                        facility.value.replace('_', " ")
                    )),
                    Some(format!(
                        "{} {}",
                        within.value.number, within.value.unit.value
                    )),
                    Some("min".to_string()),
                )
            }
            PredicateAst::Have(expr) => {
                let checked = self.condition(expr, "what the rule requires");
                let mut sides = None;
                let mut labels = (None, None, None);
                if let Expr::Binary {
                    op, left, right, ..
                } = expr
                    && op.is_comparison()
                    && let Some(TExpr::Binary {
                        left: l, right: r, ..
                    }) = &checked
                {
                    let ty = self.type_of_checked(left);
                    if ty.is_some_and(Ty::is_ordered) {
                        sides = Some(((**l).clone(), (**r).clone()));
                        labels = (
                            Some(render(left)),
                            Some(render(right)),
                            (ty == Some(Ty::Duration)).then(|| "min".to_string()),
                        );
                    }
                }
                let expr = checked?;
                (
                    Predicate::Have { expr, sides },
                    labels.0,
                    labels.1,
                    labels.2,
                )
            }
        };

        Some(Rule {
            name: ast.name.value.clone(),
            title: ast.title.clone(),
            soft,
            weight,
            quantifier,
            subject,
            filter: match (&ast.filter, filter) {
                (Some(_), None) => return None,
                (_, f) => f,
            },
            predicate,
            reads: self.reads.into_iter().collect(),
            observed_label,
            limit_label,
            unit,
        })
    }

    fn type_of_checked(&mut self, expr: &Expr) -> Option<Ty> {
        // Re-typing a side that already checked cannot add new problems worth
        // showing twice, so check into a scratch list.
        let mut scratch = Vec::new();
        let mut checker = Checker {
            source_rule: self.source_rule,
            problems: &mut scratch,
            reads: BTreeSet::new(),
            entity: self.entity,
        };
        checker.expr(expr, None).map(|(_, ty)| ty)
    }

    fn modes(&mut self, modes: &ModesAst) -> Vec<cp_sim::Mode> {
        match modes {
            ModesAst::Any(_) => MODE_WORDS.iter().map(|&(_, m)| m).collect(),
            ModesAst::List(list) => {
                let mut out = Vec::new();
                for word in list {
                    match MODE_WORDS.iter().find(|(w, _)| *w == word.value) {
                        Some(&(_, mode)) if out.contains(&mode) => self.error(Problem::warning(
                            word.span,
                            format!("`{}` is already listed", word.value),
                        )),
                        Some(&(_, mode)) => out.push(mode),
                        None => {
                            let help = did_you_mean(
                                &word.value,
                                MODE_WORDS.iter().map(|(w, _)| *w),
                            )
                            .map_or_else(
                                || {
                                    "ways to travel are walk, car and transit, or `any mode`"
                                        .to_string()
                                },
                                |s| format!("did you mean `{s}`?"),
                            );
                            self.error(
                                Problem::error(
                                    word.span,
                                    format!("unknown way to travel `{}`", word.value),
                                )
                                .with_help(help),
                            );
                        }
                    }
                }
                out.sort_unstable();
                out
            }
        }
    }

    /// An expression that must be true or false.
    fn condition(&mut self, expr: &Expr, what: &str) -> Option<TExpr> {
        let (texpr, ty) = self.expr(expr, Some(Ty::Bool))?;
        if ty != Ty::Bool {
            self.error(
                Problem::error(
                    expr.span(),
                    format!(
                        "{what} must be true or false, but this is {}",
                        ty.describe()
                    ),
                )
                .with_help("compare it with something, as in `lanes >= 2`"),
            );
            return None;
        }
        Some(texpr)
    }

    fn attribute(&self, name: &str) -> Option<&'static AttrInfo> {
        attributes(self.entity).iter().find(|a| a.word == name)
    }

    /// Types an expression. `hint` is the type the context expects, used to
    /// tell enum values apart (`park` is both a land use and a facility kind).
    fn expr(&mut self, expr: &Expr, hint: Option<Ty>) -> Option<(TExpr, Ty)> {
        match expr {
            Expr::Number { text, unit, span } => match unit {
                None => Some((TExpr::Const(Const::Number(to_f64(text))), Ty::Number)),
                Some(u) => match duration_ds(text, u, *span) {
                    Ok(ds) => Some((TExpr::Const(Const::Duration(f64::from(ds))), Ty::Duration)),
                    Err(p) => {
                        self.error(p);
                        None
                    }
                },
            },
            Expr::Text { value, .. } => Some((TExpr::Const(Const::Text(value.clone())), Ty::Text)),
            Expr::Word { name, span } => self.word(name, *span, hint),
            Expr::Neg { expr, span } => {
                let (inner, ty) = self.expr(expr, hint)?;
                if !ty.is_ordered() {
                    self.error(Problem::error(
                        *span,
                        format!("cannot negate {}", ty.describe()),
                    ));
                    return None;
                }
                Some((TExpr::Neg(Box::new(inner)), ty))
            }
            Expr::Not { expr, span } => {
                let (inner, ty) = self.expr(expr, Some(Ty::Bool))?;
                if ty != Ty::Bool {
                    self.error(Problem::error(
                        *span,
                        format!("`not` needs true or false, not {}", ty.describe()),
                    ));
                    return None;
                }
                Some((TExpr::Not(Box::new(inner)), Ty::Bool))
            }
            Expr::Binary {
                op,
                op_span,
                left,
                right,
            } => self.binary(*op, *op_span, left, right),
        }
    }

    fn word(&mut self, name: &str, span: Span, hint: Option<Ty>) -> Option<(TExpr, Ty)> {
        if let Some(info) = self.attribute(name) {
            self.reads.insert(info.reads);
            return Some((TExpr::Attr(info.attr), info.ty));
        }
        match name {
            "true" => return Some((TExpr::Const(Const::Bool(true)), Ty::Bool)),
            "false" => return Some((TExpr::Const(Const::Bool(false)), Ty::Bool)),
            _ => {}
        }
        let matches: Vec<EnumVal> = EnumVal::ALL
            .iter()
            .filter(|(w, _)| *w == name)
            .map(|&(_, v)| v)
            .collect();
        let chosen = match matches.as_slice() {
            [] => None,
            [only] => Some(*only),
            several => several
                .iter()
                .copied()
                .find(|v| Some(v.ty()) == hint)
                .or_else(|| {
                    let kinds = several
                        .iter()
                        .map(|v| v.ty().describe())
                        .collect::<Vec<_>>()
                        .join(" or ");
                    self.error(
                        Problem::error(span, format!("`{name}` could be {kinds}"))
                            .with_help("compare it with an attribute, as in `use = park`"),
                    );
                    None
                }),
        };
        if let Some(value) = chosen {
            return Some((TExpr::Const(Const::Enum(value)), value.ty()));
        }
        if !matches.is_empty() {
            return None;
        }

        // Compared with an enum attribute, the word was meant as one of its values.
        if let Some(ty) =
            hint.filter(|t| !matches!(t, Ty::Number | Ty::Duration | Ty::Bool | Ty::Text))
        {
            let values: Vec<&str> = EnumVal::ALL
                .iter()
                .filter(|(_, v)| v.ty() == ty)
                .map(|(w, _)| *w)
                .collect();
            let help = did_you_mean(name, values.iter().copied()).map_or_else(
                || {
                    format!(
                        "it can be {}",
                        values
                            .iter()
                            .map(|v| format!("`{v}`"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                },
                |s| format!("did you mean `{s}`?"),
            );
            self.error(
                Problem::error(span, format!("`{name}` is not {}", ty.describe())).with_help(help),
            );
            return None;
        }

        let entity = match self.entity {
            EntityKind::Zone => "zone",
            EntityKind::Road => "road",
            EntityKind::Hub => "hub",
            EntityKind::Line => "line",
            EntityKind::Stop => "stop",
            EntityKind::Facility => "facility",
        };
        let attrs = attributes(self.entity).iter().map(|a| a.word);
        let values = EnumVal::ALL
            .iter()
            .filter(|(_, v)| hint.is_none_or(|h| v.ty() == h))
            .map(|(w, _)| *w);
        let suggestion = did_you_mean(name, attrs.clone().chain(values));
        let known = attrs
            .map(|a| format!("`{a}`"))
            .collect::<Vec<_>>()
            .join(", ");
        let help = suggestion.map_or_else(
            || format!("a {entity} has {known}"),
            |s| format!("did you mean `{s}`?"),
        );
        self.error(Problem::error(span, format!("a {entity} has no `{name}`")).with_help(help));
        None
    }

    fn binary(
        &mut self,
        op: BinOp,
        op_span: Span,
        left: &Expr,
        right: &Expr,
    ) -> Option<(TExpr, Ty)> {
        let bool_hint = matches!(op, BinOp::And | BinOp::Or).then_some(Ty::Bool);
        // Type an attribute side first, so a bare enum value on the other side
        // gets its type from it.
        let bare =
            |e: &Expr| matches!(e, Expr::Word { name, .. } if self.attribute(name).is_none());
        let (l, r) = if bare(left) && !bare(right) {
            let r = self.expr(right, bool_hint);
            let l = self.expr(left, r.as_ref().map(|(_, t)| *t).or(bool_hint));
            (l, r)
        } else {
            let l = self.expr(left, bool_hint);
            let r = self.expr(right, l.as_ref().map(|(_, t)| *t).or(bool_hint));
            (l, r)
        };
        let ((l, lt), (r, rt)) = (l?, r?);
        let node = |l: TExpr, r: TExpr| TExpr::Binary {
            op,
            left: Box::new(l),
            right: Box::new(r),
        };
        let mismatch = |this: &mut Self, message: String| {
            this.error(Problem::error(op_span, message));
            None
        };
        use Ty::{Bool, Duration as Dur, Number as Num};
        match op {
            BinOp::And | BinOp::Or => {
                if lt == Bool && rt == Bool {
                    Some((node(l, r), Bool))
                } else {
                    mismatch(
                        self,
                        format!(
                            "`{}` joins true-or-false conditions, not {} and {}",
                            op.symbol(),
                            lt.describe(),
                            rt.describe()
                        ),
                    )
                }
            }
            BinOp::Eq | BinOp::Ne => {
                if lt == rt {
                    Some((node(l, r), Bool))
                } else {
                    mismatch(
                        self,
                        format!("cannot compare {} with {}", lt.describe(), rt.describe()),
                    )
                }
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                if lt == rt && lt.is_ordered() {
                    Some((node(l, r), Bool))
                } else if lt == rt {
                    mismatch(
                        self,
                        format!("{} has no order; use `=` or `!=`", lt.describe()),
                    )
                } else {
                    let help = if (lt, rt) == (Dur, Num) || (lt, rt) == (Num, Dur) {
                        " (give the number a unit, such as `15 min`)"
                    } else {
                        ""
                    };
                    mismatch(
                        self,
                        format!(
                            "cannot compare {} with {}{help}",
                            lt.describe(),
                            rt.describe()
                        ),
                    )
                }
            }
            BinOp::Add | BinOp::Sub => match (lt, rt) {
                (Num, Num) | (Dur, Dur) => Some((node(l, r), lt)),
                _ => mismatch(
                    self,
                    format!(
                        "cannot {} {} and {}",
                        if op == BinOp::Add { "add" } else { "subtract" },
                        lt.describe(),
                        rt.describe()
                    ),
                ),
            },
            BinOp::Mul => match (lt, rt) {
                (Num, Num) => Some((node(l, r), Num)),
                (Dur, Num) | (Num, Dur) => Some((node(l, r), Dur)),
                _ => mismatch(
                    self,
                    format!("cannot multiply {} by {}", lt.describe(), rt.describe()),
                ),
            },
            BinOp::Div => match (lt, rt) {
                (Num, Num) | (Dur, Dur) => Some((node(l, r), Num)),
                (Dur, Num) => Some((node(l, r), Dur)),
                _ => mismatch(
                    self,
                    format!("cannot divide {} by {}", lt.describe(), rt.describe()),
                ),
            },
        }
    }
}

/// An expression as text, normalised (single spaces, no brackets kept), for
/// labels such as "0.9 * capacity".
fn render(e: &Expr) -> String {
    match e {
        Expr::Number { text, unit, .. } => match unit {
            Some(u) => format!("{text} {}", u.value),
            None => text.clone(),
        },
        Expr::Text { value, .. } => format!("\"{value}\""),
        Expr::Word { name, .. } => name.clone(),
        Expr::Neg { expr, .. } => format!("-{}", render(expr)),
        Expr::Not { expr, .. } => format!("not {}", render(expr)),
        Expr::Binary {
            op, left, right, ..
        } => format!("{} {} {}", render(left), op.symbol(), render(right)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;
    use crate::parser::parse;

    fn check_str(source: &str) -> (Vec<Rule>, Vec<Problem>) {
        let mut problems = Vec::new();
        let tokens = lex(source, &mut problems);
        let asts = parse(&tokens, &mut problems);
        let rules = check_rules(&asts, &mut problems);
        (rules, problems)
    }

    fn first_error(source: &str) -> Problem {
        let (_, problems) = check_str(source);
        problems
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("no problem in {source}"))
    }

    #[test]
    fn decimals_are_exact() {
        assert_eq!(
            decimal("97.5"),
            Some(Decimal {
                mantissa: 975,
                scale: 1
            })
        );
        assert_eq!(
            decimal("15"),
            Some(Decimal {
                mantissa: 15,
                scale: 0
            })
        );
        assert_eq!(decimal("1".repeat(40).as_str()), None);
    }

    #[test]
    fn times_become_whole_deciseconds() {
        let unit = |u: &str| Spanned {
            value: u.to_string(),
            span: Span::default(),
        };
        assert_eq!(duration_ds("15", &unit("min"), Span::default()), Ok(9_000));
        assert_eq!(duration_ds("7.5", &unit("min"), Span::default()), Ok(4_500));
        assert_eq!(
            duration_ds("0.15", &unit("s"), Span::default()).map_err(|p| p.message),
            Err("times are counted in tenths of a second".into())
        );
        assert_eq!(duration_ds("1", &unit("h"), Span::default()), Ok(36_000));
    }

    #[test]
    fn checks_the_plan_examples_and_declares_what_they_read() {
        let (rules, problems) = check_str(
            "rule hospital_access every zone where use = residential must reach hospital within 15 min by any mode
             rule school_access at least 95% of residents must reach school within 20 min by walk or transit
             rule road_load every road must have peak_load <= 0.9 * capacity
             rule hub_crowding every hub must have peak_passengers <= limit
             rule green_space soft weight 0.5 every zone where use = residential must reach park within 10 min by walk",
        );
        assert!(problems.is_empty(), "{problems:#?}");
        assert_eq!(rules.len(), 5);
        assert_eq!(rules[0].reads.len(), 4); // world + three access tables
        assert_eq!(rules[1].quantifier, Quantifier::AtLeast { tenths: 950 });
        assert_eq!(rules[2].reads, vec![Quantity::World, Quantity::RoadLoads]);
        assert_eq!(rules[2].observed_label.as_deref(), Some("peak_load"));
        assert_eq!(rules[2].limit_label.as_deref(), Some("0.9 * capacity"));
        assert!(rules[4].soft);
        assert_eq!(rules[4].weight, 0.5);
        assert!(matches!(
            rules[4].predicate,
            Predicate::Reach {
                limit_ds: 6_000,
                ..
            }
        ));
    }

    #[test]
    fn park_takes_its_type_from_context() {
        let (rules, problems) = check_str(
            "rule a every zone where park = use must have jobs >= 0
             rule b every facility where kind = park must have capacity >= 0",
        );
        assert!(problems.is_empty(), "{problems:#?}");
        assert_eq!(rules.len(), 2);
        assert!(
            first_error("rule a every zone where park must have jobs >= 0")
                .message
                .contains("could be")
        );
    }

    #[test]
    fn suggests_fixes() {
        let cases = [
            (
                "rule a every zone must reach hospitl within 15 min by car",
                "unknown facility `hospitl`",
                Some("did you mean `hospital`?"),
            ),
            (
                "rule a every zone must reach school within 15 min by bike",
                "unknown way to travel `bike`",
                None,
            ),
            (
                "rule a every road where lane > 1 must have peak_load < capacity",
                "a road has no `lane`",
                Some("did you mean `lanes`?"),
            ),
            (
                "rule a every zoen must have jobs > 0",
                "a rule cannot check `zoen`",
                Some("did you mean `zone`?"),
            ),
            (
                "rule a every road must reach park within 5 min by walk",
                "only zones",
                None,
            ),
            (
                "rule a every residents must reach park within 5 min by walk",
                "can only be counted with",
                None,
            ),
            (
                "rule a no road must have peak_load > capacity",
                "write `may` here",
                None,
            ),
            (
                "rule a every road must have peak_load",
                "must be true or false",
                None,
            ),
            (
                "rule a every road must have peak_load < 15 min",
                "cannot compare a number with a time",
                None,
            ),
            (
                "rule a every road where class = residential must have lanes > 0",
                "cannot compare a road class with a land use",
                None,
            ),
            (
                "rule a every road where class = arterail must have lanes > 0",
                "`arterail` is not a road class",
                Some("did you mean `arterial`?"),
            ),
            (
                "rule a every line where mode = metro must have stops > 0",
                "`metro` is not a transit mode",
                Some("it can be `bus`, `tram`"),
            ),
            (
                "rule a at least 150% of zones must have jobs > 0",
                "more than 100%",
                None,
            ),
            (
                "rule a soft weight 0 every road must have lanes > 0",
                "weight must be above 0",
                None,
            ),
            (
                "rule a every road must have lanes > 0\nrule a every hub must have limit > 0",
                "already a rule called `a`",
                None,
            ),
        ];
        for (source, message, help) in cases {
            let p = first_error(source);
            assert!(
                p.message.contains(message),
                "{source}\n  got: {}",
                p.message
            );
            if help.is_some() {
                assert_eq!(p.help.as_deref(), help, "{source}");
            }
        }
    }

    #[test]
    fn broken_rules_are_dropped_and_good_ones_kept() {
        let (rules, problems) = check_str(
            "rule good every road must have lanes >= 1
             rule bad every road must have lane >= 1",
        );
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].name, "good");
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn durations_and_numbers_combine_sensibly() {
        let (_, problems) = check_str(
            "rule a every line must have headway <= 10 min and headway / 2 < 6 min and stops * 1 > 1",
        );
        assert!(problems.is_empty(), "{problems:#?}");
    }
}

//! Recursive-descent parser. One problem per broken rule: after an error it
//! skips to the next `rule` and carries on, so one typo does not hide the
//! rest of the file.
//!
//! ```text
//! file       = { rule }
//! rule       = "rule" NAME [TITLE] [ "hard" | "soft" ["weight" NUMBER] ]
//!              quantifier SUBJECT ["where" expr] ("must" | "may") predicate
//! quantifier = "every" | "no" | "at" "least" NUMBER "%" "of"
//! predicate  = "reach" FACILITY "within" NUMBER UNIT "by" modes
//!            | "have" expr
//! modes      = "any" "mode" | MODE { "or" MODE }
//! expr       = and { "or" and }          and  = not { "and" not }
//! not        = "not" not | compare       compare = sum [ cmp sum ]
//! sum        = product { ("+"|"-") product }
//! product    = unary { ("*"|"/") unary } unary = "-" unary | atom
//! atom       = NUMBER [UNIT] | TITLE | WORD | "(" expr ")"
//! ```

use crate::ast::{
    BinOp, Duration, Expr, ModesAst, PredicateAst, QuantifierAst, RuleAst, SeverityAst, Spanned,
};
use crate::diag::{Problem, Span, did_you_mean};
use crate::lexer::{Tok, Token};

/// Words that end or structure a rule and so cannot be values.
const STRUCTURE: [&str; 17] = [
    "rule", "hard", "soft", "weight", "every", "no", "at", "least", "of", "where", "must", "may",
    "reach", "within", "by", "have", "not",
];

/// Time units, as accepted after a number.
pub const UNITS: [&str; 13] = [
    "s", "sec", "secs", "second", "seconds", "min", "mins", "minute", "minutes", "h", "hr", "hour",
    "hours",
];

/// Deepest nesting of brackets, negation and `not` before the parser gives up
/// (keeps pathological input from exhausting the stack).
const MAX_DEPTH: u32 = 64;

type Parse<T> = Result<T, Problem>;

pub fn parse(tokens: &[Token], problems: &mut Vec<Problem>) -> Vec<RuleAst> {
    let mut parser = Parser {
        tokens,
        at: 0,
        depth: 0,
    };
    let mut rules = Vec::new();
    loop {
        match &parser.peek().tok {
            Tok::Eof => break,
            Tok::Word(w) if w == "rule" => match parser.rule() {
                Ok(rule) => rules.push(rule),
                Err(problem) => {
                    problems.push(problem);
                    parser.skip_to_next_rule();
                }
            },
            other => {
                let help = match other {
                    Tok::Word(w) => did_you_mean(w, ["rule"]).map(|_| "did you mean `rule`?"),
                    _ => None,
                };
                let problem = Problem::error(
                    parser.peek().span,
                    format!(
                        "expected `rule` to start a rule, found {}",
                        other.describe()
                    ),
                );
                problems.push(match help {
                    Some(h) => problem.with_help(h),
                    None => problem.with_help("each rule starts with `rule name`"),
                });
                parser.bump();
                parser.skip_to_next_rule();
            }
        }
    }
    rules
}

struct Parser<'t> {
    tokens: &'t [Token],
    at: usize,
    depth: u32,
}

impl<'t> Parser<'t> {
    fn peek(&self) -> &'t Token {
        &self.tokens[self.at.min(self.tokens.len() - 1)]
    }

    fn bump(&mut self) -> &'t Token {
        let token = self.peek();
        if self.at < self.tokens.len() - 1 {
            self.at += 1;
        }
        token
    }

    fn previous_end(&self) -> usize {
        self.tokens[self.at.saturating_sub(1)].span.end
    }

    fn skip_to_next_rule(&mut self) {
        loop {
            match &self.peek().tok {
                Tok::Eof => return,
                Tok::Word(w) if w == "rule" => return,
                _ => {
                    self.bump();
                }
            }
        }
    }

    fn at_word(&self, word: &str) -> bool {
        matches!(&self.peek().tok, Tok::Word(w) if w == word)
    }

    fn eat_word(&mut self, word: &str) -> Option<Span> {
        if self.at_word(word) {
            Some(self.bump().span)
        } else {
            None
        }
    }

    fn expect_word(&mut self, word: &str, context: &str) -> Parse<Span> {
        if let Some(span) = self.eat_word(word) {
            return Ok(span);
        }
        let found = self.peek();
        let problem = Problem::error(
            found.span,
            format!(
                "expected `{word}` {context}, found {}",
                found.tok.describe()
            ),
        );
        Err(match &found.tok {
            Tok::Word(w) if did_you_mean(w, [word]).is_some() => {
                problem.with_help(format!("did you mean `{word}`?"))
            }
            _ => problem,
        })
    }

    /// Any word that is not part of the rule structure.
    fn name(&mut self, what: &str) -> Parse<Spanned<String>> {
        let token = self.peek();
        match &token.tok {
            Tok::Word(w) if !STRUCTURE.contains(&w.as_str()) => {
                self.bump();
                Ok(Spanned {
                    value: w.clone(),
                    span: token.span,
                })
            }
            other => Err(Problem::error(
                token.span,
                format!("expected {what}, found {}", other.describe()),
            )),
        }
    }

    fn rule(&mut self) -> Parse<RuleAst> {
        let start = self.expect_word("rule", "")?;
        let name = self.name("a rule name such as `hospital_access`")?;
        let title = match &self.peek().tok {
            Tok::Text(t) => {
                self.bump();
                Some(t.clone())
            }
            _ => None,
        };

        let severity = if let Some(span) = self.eat_word("hard") {
            SeverityAst::Hard(span)
        } else if let Some(span) = self.eat_word("soft") {
            let weight = if self.eat_word("weight").is_some() {
                let token = self.peek();
                match &token.tok {
                    Tok::Number(n) => {
                        self.bump();
                        Some(Spanned {
                            value: n.clone(),
                            span: token.span,
                        })
                    }
                    other => {
                        return Err(Problem::error(
                            token.span,
                            format!(
                                "expected a weight such as `0.5`, found {}",
                                other.describe()
                            ),
                        ));
                    }
                }
            } else {
                None
            };
            SeverityAst::Soft { span, weight }
        } else {
            SeverityAst::Default
        };

        let quantifier = self.quantifier()?;
        let subject = self.name("what the rule checks, such as `zone` or `road`")?;
        let filter = if self.eat_word("where").is_some() {
            Some(self.expr()?)
        } else {
            None
        };

        let verb_token = self.peek();
        let verb = match &verb_token.tok {
            Tok::Word(w) if w == "must" || w == "may" => {
                self.bump();
                Spanned {
                    value: w.clone(),
                    span: verb_token.span,
                }
            }
            other => {
                let message = if filter.is_some() {
                    format!(
                        "expected `must` or `may` after the condition, found {}",
                        other.describe()
                    )
                } else {
                    format!(
                        "expected `where`, `must` or `may` after `{}`, found {}",
                        subject.value,
                        other.describe()
                    )
                };
                return Err(Problem::error(verb_token.span, message));
            }
        };

        let predicate = self.predicate()?;
        Ok(RuleAst {
            name,
            title,
            severity,
            quantifier,
            subject,
            filter,
            verb,
            predicate,
            span: Span::new(start.start, self.previous_end()),
        })
    }

    fn quantifier(&mut self) -> Parse<Spanned<QuantifierAst>> {
        if let Some(span) = self.eat_word("every") {
            return Ok(Spanned {
                value: QuantifierAst::Every,
                span,
            });
        }
        if let Some(span) = self.eat_word("no") {
            return Ok(Spanned {
                value: QuantifierAst::No,
                span,
            });
        }
        if let Some(start) = self.eat_word("at") {
            self.expect_word("least", "in `at least N% of`")?;
            let token = self.peek();
            let Tok::Number(n) = &token.tok else {
                return Err(Problem::error(
                    token.span,
                    format!(
                        "expected a percentage such as `95%`, found {}",
                        token.tok.describe()
                    ),
                ));
            };
            self.bump();
            let percent = Spanned {
                value: n.clone(),
                span: token.span,
            };
            if self.peek().tok != Tok::Percent {
                return Err(
                    Problem::error(self.peek().span, "expected `%` after the percentage")
                        .with_help(format!("write `{n}%`")),
                );
            }
            self.bump();
            self.expect_word("of", "after the percentage")?;
            return Ok(Spanned {
                value: QuantifierAst::AtLeast(percent),
                span: Span::new(start.start, self.previous_end()),
            });
        }
        let token = self.peek();
        let problem = Problem::error(
            token.span,
            format!(
                "expected `every`, `no` or `at least N% of`, found {}",
                token.tok.describe()
            ),
        );
        Err(match &token.tok {
            Tok::Word(w) => match did_you_mean(w, ["every", "no", "at"]) {
                Some(s) => problem.with_help(format!("did you mean `{s}`?")),
                None => problem,
            },
            _ => problem,
        })
    }

    fn predicate(&mut self) -> Parse<PredicateAst> {
        if self.eat_word("reach").is_some() {
            let facility = self.name("a facility such as `hospital`")?;
            self.expect_word("within", "after the facility")?;
            let start = self.peek().span;
            let Tok::Number(number) = &self.peek().tok else {
                return Err(Problem::error(
                    start,
                    format!(
                        "expected a time such as `15 min`, found {}",
                        self.peek().tok.describe()
                    ),
                ));
            };
            self.bump();
            let unit = self.unit()?.ok_or_else(|| {
                Problem::error(start, format!("`{number}` needs a unit"))
                    .with_help(format!("write `{number} min`"))
            })?;
            let within = Spanned {
                span: start.to(unit.span),
                value: Duration {
                    number: number.clone(),
                    unit,
                },
            };
            self.expect_word("by", "after the time limit")?;
            let modes = if let Some(span) = self.eat_word("any") {
                let end = self.expect_word("mode", "after `any`")?;
                ModesAst::Any(span.to(end))
            } else {
                let mut modes =
                    vec![self.name("a way to travel: `walk`, `car`, `transit` or `any mode`")?];
                while self.eat_word("or").is_some() {
                    modes.push(self.name("a way to travel: `walk`, `car` or `transit`")?);
                }
                ModesAst::List(modes)
            };
            return Ok(PredicateAst::Reach {
                facility,
                within,
                modes,
            });
        }
        if self.eat_word("have").is_some() {
            return Ok(PredicateAst::Have(self.expr()?));
        }
        let token = self.peek();
        let problem = Problem::error(
            token.span,
            format!("expected `reach` or `have`, found {}", token.tok.describe()),
        );
        Err(match &token.tok {
            Tok::Word(w) => match did_you_mean(w, ["reach", "have"]) {
                Some(s) => problem.with_help(format!("did you mean `{s}`?")),
                None => problem,
            },
            _ => problem,
        })
    }

    /// A unit after a number, if there is one.
    fn unit(&mut self) -> Parse<Option<Spanned<String>>> {
        let token = self.peek();
        let Tok::Word(w) = &token.tok else {
            return Ok(None);
        };
        if UNITS.contains(&w.as_str()) {
            self.bump();
            return Ok(Some(Spanned {
                value: w.clone(),
                span: token.span,
            }));
        }
        if let Some(unit) = did_you_mean(w, UNITS) {
            return Err(
                Problem::error(token.span, format!("unknown time unit `{w}`"))
                    .with_help(format!("did you mean `{unit}`?")),
            );
        }
        Ok(None)
    }

    fn nested<T>(&mut self, span: Span, f: impl FnOnce(&mut Self) -> Parse<T>) -> Parse<T> {
        if self.depth >= MAX_DEPTH {
            return Err(Problem::error(span, "this expression is nested too deeply"));
        }
        self.depth += 1;
        let result = f(self);
        self.depth -= 1;
        result
    }

    fn expr(&mut self) -> Parse<Expr> {
        self.binary_chain(&[("or", BinOp::Or)], Self::and)
    }

    fn and(&mut self) -> Parse<Expr> {
        self.binary_chain(&[("and", BinOp::And)], Self::not)
    }

    fn binary_chain(
        &mut self,
        ops: &[(&str, BinOp)],
        next: fn(&mut Self) -> Parse<Expr>,
    ) -> Parse<Expr> {
        let mut left = next(self)?;
        loop {
            let Some(&(_, op)) = ops.iter().find(|(word, _)| self.at_word(word)) else {
                return Ok(left);
            };
            let op_span = self.bump().span;
            let right = next(self)?;
            left = Expr::Binary {
                op,
                op_span,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
    }

    fn not(&mut self) -> Parse<Expr> {
        if let Some(span) = self.eat_word("not") {
            let expr = self.nested(span, Self::not)?;
            return Ok(Expr::Not {
                span: span.to(expr.span()),
                expr: Box::new(expr),
            });
        }
        self.compare()
    }

    fn compare(&mut self) -> Parse<Expr> {
        let left = self.sum()?;
        let op = match self.peek().tok {
            Tok::Eq => BinOp::Eq,
            Tok::Ne => BinOp::Ne,
            Tok::Lt => BinOp::Lt,
            Tok::Le => BinOp::Le,
            Tok::Gt => BinOp::Gt,
            Tok::Ge => BinOp::Ge,
            _ => return Ok(left),
        };
        let op_span = self.bump().span;
        let right = self.sum()?;
        if matches!(
            self.peek().tok,
            Tok::Eq | Tok::Ne | Tok::Lt | Tok::Le | Tok::Gt | Tok::Ge
        ) {
            return Err(
                Problem::error(self.peek().span, "comparisons cannot be chained")
                    .with_help("join them with `and`, as in `a < b and b < c`"),
            );
        }
        Ok(Expr::Binary {
            op,
            op_span,
            left: Box::new(left),
            right: Box::new(right),
        })
    }

    fn sum(&mut self) -> Parse<Expr> {
        let mut left = self.product()?;
        loop {
            let op = match self.peek().tok {
                Tok::Plus => BinOp::Add,
                Tok::Minus => BinOp::Sub,
                _ => return Ok(left),
            };
            let op_span = self.bump().span;
            let right = self.product()?;
            left = Expr::Binary {
                op,
                op_span,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
    }

    fn product(&mut self) -> Parse<Expr> {
        let mut left = self.unary()?;
        loop {
            let op = match self.peek().tok {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                _ => return Ok(left),
            };
            let op_span = self.bump().span;
            let right = self.unary()?;
            left = Expr::Binary {
                op,
                op_span,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
    }

    fn unary(&mut self) -> Parse<Expr> {
        if self.peek().tok == Tok::Minus {
            let span = self.bump().span;
            let expr = self.nested(span, Self::unary)?;
            return Ok(Expr::Neg {
                span: span.to(expr.span()),
                expr: Box::new(expr),
            });
        }
        self.atom()
    }

    fn atom(&mut self) -> Parse<Expr> {
        let token = self.peek();
        match &token.tok {
            Tok::Number(text) => {
                self.bump();
                let unit = self.unit()?;
                let span = unit.as_ref().map_or(token.span, |u| token.span.to(u.span));
                Ok(Expr::Number {
                    text: text.clone(),
                    unit,
                    span,
                })
            }
            Tok::Text(value) => {
                self.bump();
                Ok(Expr::Text {
                    value: value.clone(),
                    span: token.span,
                })
            }
            Tok::Word(w) if !STRUCTURE.contains(&w.as_str()) && w != "and" && w != "or" => {
                self.bump();
                Ok(Expr::Word {
                    name: w.clone(),
                    span: token.span,
                })
            }
            Tok::LParen => {
                let open = self.bump().span;
                let inner = self.nested(open, Self::expr)?;
                if self.peek().tok != Tok::RParen {
                    return Err(Problem::error(
                        self.peek().span,
                        format!("expected `)`, found {}", self.peek().tok.describe()),
                    )
                    .with_help("every `(` needs a matching `)`"));
                }
                self.bump();
                Ok(inner)
            }
            other => Err(Problem::error(
                token.span,
                format!("expected a value, found {}", other.describe()),
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    fn parse_str(source: &str) -> (Vec<RuleAst>, Vec<Problem>) {
        let mut problems = Vec::new();
        let tokens = lex(source, &mut problems);
        let rules = parse(&tokens, &mut problems);
        (rules, problems)
    }

    #[test]
    fn parses_the_plan_examples() {
        let (rules, problems) = parse_str(
            r#"
            rule hospital_access "Every home within 15 minutes of a hospital"
              every zone where use = residential
              must reach hospital within 15 min by any mode

            rule school_access
              at least 95% of residents
              must reach school within 20 min by walk or transit

            rule road_load
              every road
              must have peak_load <= 0.9 * capacity

            rule green_space soft weight 0.5
              every zone where use = residential
              must reach park within 10 min by walk
            "#,
        );
        assert!(problems.is_empty(), "{problems:#?}");
        assert_eq!(rules.len(), 4);
        assert_eq!(
            rules[0].title.as_deref(),
            Some("Every home within 15 minutes of a hospital")
        );
        assert!(
            matches!(rules[1].quantifier.value, QuantifierAst::AtLeast(ref p) if p.value == "95")
        );
        assert!(
            matches!(rules[3].severity, SeverityAst::Soft { weight: Some(ref w), .. } if w.value == "0.5")
        );
        let PredicateAst::Have(Expr::Binary { op, right, .. }) = &rules[2].predicate else {
            panic!("road_load should compare");
        };
        assert_eq!(*op, BinOp::Le);
        assert!(matches!(**right, Expr::Binary { op: BinOp::Mul, .. }));
    }

    #[test]
    fn arithmetic_binds_tighter_than_comparison_and_logic() {
        let (rules, problems) = parse_str(
            "rule r every road where lanes > 1 and not class = local or length < 2 * 100 must have true",
        );
        assert!(problems.is_empty(), "{problems:#?}");
        let Some(Expr::Binary {
            op: BinOp::Or,
            left,
            ..
        }) = &rules[0].filter
        else {
            panic!("`or` should be outermost");
        };
        assert!(matches!(**left, Expr::Binary { op: BinOp::And, .. }));
    }

    #[test]
    fn recovers_at_the_next_rule() {
        let (rules, problems) = parse_str(
            "rule a every zone must reach hospital witin 15 min by car\nrule b every road must have lanes >= 1",
        );
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].name.value, "b");
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].help.as_deref(), Some("did you mean `within`?"));
    }

    #[test]
    fn explains_common_mistakes() {
        let cases = [
            (
                "rule a every zone must reach park within 10 by walk",
                "`10` needs a unit",
            ),
            (
                "rule a every zone must reach park within 10 mn by walk",
                "unknown time unit `mn`",
            ),
            (
                "rule a at least 95 of zones must have jobs > 0",
                "expected `%` after the percentage",
            ),
            (
                "rule a every road must have 1 < lanes < 3",
                "comparisons cannot be chained",
            ),
            ("rule a every road must have (lanes > 1", "expected `)`"),
            (
                "rule a evry road must have lanes > 1",
                "expected `every`, `no` or `at least N% of`",
            ),
            ("zone a", "expected `rule` to start a rule"),
        ];
        for (source, expected) in cases {
            let (_, problems) = parse_str(source);
            assert!(
                problems
                    .first()
                    .is_some_and(|p| p.message.contains(expected)),
                "{source}: {problems:#?}"
            );
        }
    }

    #[test]
    fn deep_nesting_is_an_error_not_a_crash() {
        let source = format!("rule a every road must have {}1", "(".repeat(10_000));
        let (_, problems) = parse_str(&source);
        assert!(problems[0].message.contains("nested too deeply"));
        let source = format!("rule a every road must have {}1", "-".repeat(10_000));
        let (_, problems) = parse_str(&source);
        assert!(problems[0].message.contains("nested too deeply"));
    }
}

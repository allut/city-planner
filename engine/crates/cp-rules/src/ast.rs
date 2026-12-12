//! The syntax tree, exactly as written. Names are not resolved yet.

use crate::diag::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct Spanned<T> {
    pub value: T,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RuleAst {
    pub name: Spanned<String>,
    pub title: Option<String>,
    pub severity: SeverityAst,
    pub quantifier: Spanned<QuantifierAst>,
    /// The kind of thing checked, as written (`zone`, `roads`, `residents`...).
    pub subject: Spanned<String>,
    pub filter: Option<Expr>,
    /// `must` or `may`.
    pub verb: Spanned<String>,
    pub predicate: PredicateAst,
    /// The whole rule, for errors about it as a whole.
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SeverityAst {
    /// Nothing written: hard.
    Default,
    Hard(Span),
    Soft {
        span: Span,
        weight: Option<Spanned<String>>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum QuantifierAst {
    Every,
    No,
    /// `at least N% of`, with N as written.
    AtLeast(Spanned<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum PredicateAst {
    Reach {
        facility: Spanned<String>,
        within: Spanned<Duration>,
        modes: ModesAst,
    },
    Have(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Duration {
    pub number: String,
    pub unit: Spanned<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModesAst {
    /// `any mode`.
    Any(Span),
    /// `walk or transit`.
    List(Vec<Spanned<String>>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

impl BinOp {
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Eq => "=",
            Self::Ne => "!=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Ge => ">=",
            Self::And => "and",
            Self::Or => "or",
        }
    }

    pub const fn is_comparison(self) -> bool {
        matches!(
            self,
            Self::Eq | Self::Ne | Self::Lt | Self::Le | Self::Gt | Self::Ge
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number {
        text: String,
        unit: Option<Spanned<String>>,
        span: Span,
    },
    Text {
        value: String,
        span: Span,
    },
    /// An attribute or an enum value; the checker decides which.
    Word {
        name: String,
        span: Span,
    },
    Neg {
        expr: Box<Expr>,
        span: Span,
    },
    Not {
        expr: Box<Expr>,
        span: Span,
    },
    Binary {
        op: BinOp,
        op_span: Span,
        left: Box<Expr>,
        right: Box<Expr>,
    },
}

impl Expr {
    pub fn span(&self) -> Span {
        match self {
            Self::Number { span, .. }
            | Self::Text { span, .. }
            | Self::Word { span, .. }
            | Self::Neg { span, .. }
            | Self::Not { span, .. } => *span,
            Self::Binary { left, right, .. } => left.span().to(right.span()),
        }
    }
}

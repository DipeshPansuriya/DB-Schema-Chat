//! Our own query tree: only what the walker understands and the printer can write. Every name, operator, type,
//! function and date part in it is either data that is always quoted on printing or a fixed `enum`/static word.

pub(crate) type Name = String;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Query {
    pub with: Vec<Cte>,
    pub body: Body,
    pub order_by: Vec<Order>,
    pub limit: Option<Box<Expr>>,
    pub offset: Option<Box<Expr>>,
    pub fetch: Option<Fetch>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cte {
    pub name: Name,
    pub columns: Vec<Name>,
    /// PostgreSQL: printed `AS MATERIALIZED`, so that the server does not write its columns again at every use. Set
    /// by the rules; a statement cannot ask for it.
    pub materialized: bool,
    pub query: Query,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fetch {
    pub ties: bool,
    pub percent: bool,
    pub quantity: Box<Expr>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SetOp {
    Union,
    Except,
    Intersect,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Quantifier {
    None,
    All,
    Distinct,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Body {
    Select(Box<Select>),
    /// A parenthesised query that has its own WITH, ORDER BY or row limit.
    Nested(Box<Query>),
    Set {
        op: SetOp,
        quantifier: Quantifier,
        left: Box<Body>,
        right: Box<Body>,
    },
    Values(Vec<Vec<Expr>>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Distinct {
    No,
    All,
    Yes,
    On(Vec<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Top {
    pub quantity: Box<Expr>,
    pub percent: bool,
    pub ties: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Select {
    pub distinct: Distinct,
    pub top: Option<Top>,
    pub items: Vec<Item>,
    pub from: Vec<From>,
    pub filter: Option<Expr>,
    pub group_by: Vec<Expr>,
    pub having: Option<Expr>,
    pub windows: Vec<(Name, Window)>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Item {
    Star,
    QualifiedStar(Vec<Name>),
    Expr { expr: Expr, alias: Option<Name> },
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct From {
    pub first: Factor,
    pub joins: Vec<Join>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum JoinKind {
    Inner,
    Left,
    Right,
    Full,
    Cross,
    CrossApply,
    OuterApply,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum On {
    None,
    Expr(Expr),
    Using(Vec<Name>),
    Natural,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Join {
    pub kind: JoinKind,
    pub factor: Factor,
    pub on: On,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Alias {
    pub name: Name,
    pub columns: Vec<Name>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Factor {
    /// As written after lowering; after the rules, the stored (schema, table) or a generated WITH name.
    Table {
        name: Vec<Name>,
        alias: Option<Alias>,
    },
    Series {
        lateral: bool,
        args: Vec<Expr>,
        alias: Option<Alias>,
    },
    Derived {
        lateral: bool,
        query: Box<Query>,
        alias: Option<Alias>,
    },
    Nested(Box<From>),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Order {
    pub expr: Expr,
    pub descending: Option<bool>,
    pub nulls_first: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Concat,
    Gt,
    Lt,
    GtEq,
    LtEq,
    Eq,
    NotEq,
    And,
    Or,
    Power,
    Match,
    IMatch,
    NotMatch,
    NotIMatch,
    BitAnd,
    BitOr,
    BitXor,
}

impl BinOp {
    pub fn text(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Sub => "-",
            Self::Mul => "*",
            Self::Div => "/",
            Self::Mod => "%",
            Self::Concat => "||",
            Self::Gt => ">",
            Self::Lt => "<",
            Self::GtEq => ">=",
            Self::LtEq => "<=",
            Self::Eq => "=",
            Self::NotEq => "<>",
            Self::And => "AND",
            Self::Or => "OR",
            Self::Power | Self::BitXor => "^",
            Self::Match => "~",
            Self::IMatch => "~*",
            Self::NotMatch => "!~",
            Self::NotIMatch => "!~*",
            Self::BitAnd => "&",
            Self::BitOr => "|",
        }
    }

    pub fn compares(self) -> bool {
        matches!(self, Self::Gt | Self::Lt | Self::GtEq | Self::LtEq | Self::Eq | Self::NotEq)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum UnOp {
    Not,
    Minus,
    Plus,
    BitNot,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum IsKind {
    Null,
    NotNull,
    True,
    NotTrue,
    False,
    NotFalse,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum TrimSide {
    Both,
    Leading,
    Trailing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Length {
    Unsized,
    Sized(u64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Exact {
    Unsized,
    Precision(u64),
    Scale(u64, i64),
}

/// The ordinary built-in types a value may be cast to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SqlType {
    TinyInt,
    SmallInt,
    Int,
    BigInt,
    Numeric(Exact),
    Decimal(Exact),
    Real,
    DoublePrecision,
    Float(Exact),
    Varchar(Length),
    NVarchar(Length),
    Char(Length),
    NChar(Length),
    Text,
    Boolean,
    Bit,
    Date,
    Time(Option<u64>),
    Timestamp(Option<u64>),
    TimestampTz(Option<u64>),
    Interval,
    DateTime,
    DateTime2(Option<u64>),
    SmallDateTime,
    DateTimeOffset(Option<u64>),
    Money,
    SmallMoney,
    UniqueIdentifier,
    /// PostgreSQL.
    Uuid,
}

impl SqlType {
    /// PostgreSQL: the only types a written text is read as directly. Each is bounded: the server refuses a longer
    /// value, or the text is taken as it is.
    pub fn bounded_for_text(self) -> bool {
        matches!(
            self,
            Self::Text
                | Self::Boolean
                | Self::Int
                | Self::BigInt
                | Self::Numeric(Exact::Scale(38, 10))
                | Self::Date
                | Self::Time(None)
                | Self::Timestamp(None)
                | Self::TimestampTz(None)
                | Self::Interval
                | Self::Uuid
        )
    }
}

/// `EXTRACT` fields and `INTERVAL` units (PostgreSQL), date parts (SQL Server). The word is from a fixed list.
pub(crate) type DatePart = &'static str;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Arg {
    Expr(Expr),
    Star,
    Named(Name, Expr),
    Part(DatePart),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Bound {
    CurrentRow,
    Preceding(Option<u64>),
    Following(Option<u64>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum FrameUnits {
    Rows,
    Range,
    Groups,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Frame {
    pub units: FrameUnits,
    pub start: Bound,
    pub end: Option<Bound>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Window {
    pub base: Option<Name>,
    pub partition_by: Vec<Expr>,
    pub order_by: Vec<Order>,
    pub frame: Option<Frame>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Over {
    Named(Name),
    Spec(Window),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Call {
    /// A word from the allow-list of the dialect, in lower case.
    pub name: &'static str,
    /// Written without brackets (`current_date`).
    pub bare: bool,
    pub distinct: Option<bool>,
    pub args: Vec<Arg>,
    pub order_by: Vec<Order>,
    pub within_group: Vec<Order>,
    pub filter: Option<Box<Expr>>,
    pub over: Option<Box<Over>>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Expr {
    Column(Vec<Name>),
    Number(String),
    Str {
        value: String,
        national: bool,
    },
    Bool(bool),
    Null,
    /// PostgreSQL `date '...'`.
    Typed(SqlType, String),
    Interval(String, Option<DatePart>),
    Binary(Box<Expr>, BinOp, Box<Expr>),
    Unary(UnOp, Box<Expr>),
    Is(Box<Expr>, IsKind),
    Distinct {
        left: Box<Expr>,
        right: Box<Expr>,
        negated: bool,
    },
    Between {
        expr: Box<Expr>,
        negated: bool,
        low: Box<Expr>,
        high: Box<Expr>,
    },
    InList {
        expr: Box<Expr>,
        negated: bool,
        list: Vec<Expr>,
    },
    InQuery {
        expr: Box<Expr>,
        negated: bool,
        query: Box<Query>,
    },
    Like {
        expr: Box<Expr>,
        negated: bool,
        insensitive: bool,
        pattern: Box<Expr>,
        escape: Option<String>,
    },
    Quantified {
        left: Box<Expr>,
        op: BinOp,
        all: bool,
        query: Box<Query>,
    },
    Exists {
        negated: bool,
        query: Box<Query>,
    },
    Subquery(Box<Query>),
    Case {
        operand: Option<Box<Expr>>,
        branches: Vec<(Expr, Expr)>,
        otherwise: Option<Box<Expr>>,
    },
    Cast {
        try_: bool,
        expr: Box<Expr>,
        to: SqlType,
    },
    Convert {
        try_: bool,
        to: SqlType,
        expr: Box<Expr>,
        style: Option<String>,
    },
    Function(Box<Call>),
    Extract(DatePart, Box<Expr>),
    Substring {
        expr: Box<Expr>,
        from: Option<Box<Expr>>,
        count: Option<Box<Expr>>,
    },
    Trim {
        side: Option<TrimSide>,
        what: Option<Box<Expr>>,
        expr: Box<Expr>,
        characters: Vec<Expr>,
    },
    Position {
        needle: Box<Expr>,
        hay: Box<Expr>,
    },
    Overlay {
        expr: Box<Expr>,
        what: Box<Expr>,
        from: Box<Expr>,
        count: Option<Box<Expr>>,
    },
    AtTimeZone(Box<Expr>, Box<Expr>),
    Rollup(Vec<Vec<Expr>>),
    Cube(Vec<Vec<Expr>>),
    GroupingSets(Vec<Vec<Expr>>),
}

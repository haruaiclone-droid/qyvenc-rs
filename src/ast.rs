use std::fmt;

use crate::diagnostics::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub functions: Vec<Function>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    pub return_type: Type,
    pub effects: EffectSet,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: Type,
    pub alias: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    I32,
    I64,
    F64,
    Bool,
    Void,
    Ref { mutable: bool, inner: Box<Type> },
    Heap(Box<Type>),
}

impl Type {
    pub fn is_ref(&self) -> bool {
        matches!(self, Self::Ref { .. })
    }
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::I32 => write!(f, "i32"),
            Self::I64 => write!(f, "i64"),
            Self::F64 => write!(f, "f64"),
            Self::Bool => write!(f, "bool"),
            Self::Void => write!(f, "void"),
            Self::Ref { mutable, inner } => {
                if *mutable {
                    write!(f, "&mut {inner}")
                } else {
                    write!(f, "&{inner}")
                }
            }
            Self::Heap(inner) => write!(f, "heap<{inner}>"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectSet {
    bits: u8,
}

impl EffectSet {
    pub const IO: u8 = 0b0001;
    pub const HEAP: u8 = 0b0010;
    pub const FFI: u8 = 0b0100;
    pub const UNSAFE: u8 = 0b1000;
    pub const MEM: u8 = 0b1_0000;

    pub fn pure() -> Self {
        Self { bits: 0 }
    }

    pub fn empty() -> Self {
        Self::pure()
    }

    pub fn insert(&mut self, bit: u8) {
        self.bits |= bit;
    }

    pub fn contains(self, bit: u8) -> bool {
        self.bits & bit != 0
    }

    pub fn allows(self, callee: Self) -> bool {
        (callee.bits & !self.bits) == 0
    }

    pub fn missing_from(self, caller: Self) -> Vec<&'static str> {
        let missing = self.bits & !caller.bits;
        let mut names = Vec::new();
        if missing & Self::IO != 0 {
            names.push("io");
        }
        if missing & Self::HEAP != 0 {
            names.push("heap");
        }
        if missing & Self::FFI != 0 {
            names.push("ffi");
        }
        if missing & Self::UNSAFE != 0 {
            names.push("unsafe");
        }
        if missing & Self::MEM != 0 {
            names.push("mem");
        }
        names
    }

    pub fn names(self) -> Vec<&'static str> {
        if self.bits == 0 {
            return vec!["pure"];
        }
        let mut names = Vec::new();
        if self.contains(Self::IO) {
            names.push("io");
        }
        if self.contains(Self::HEAP) {
            names.push("heap");
        }
        if self.contains(Self::FFI) {
            names.push("ffi");
        }
        if self.contains(Self::UNSAFE) {
            names.push("unsafe");
        }
        if self.contains(Self::MEM) {
            names.push("mem");
        }
        names
    }
}

impl fmt::Display for EffectSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.names().join(", "))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Let {
        mutable: bool,
        name: String,
        ty: Type,
        init: Expr,
        span: Span,
    },
    Assign {
        target: Expr,
        value: Expr,
        span: Span,
    },
    Return {
        value: Option<Expr>,
        span: Span,
    },
    Expr {
        expr: Expr,
        span: Span,
    },
    Assume {
        condition: Expr,
        span: Span,
    },
    If {
        condition: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
        span: Span,
    },
    While {
        condition: Expr,
        body: Vec<Stmt>,
        span: Span,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

impl Expr {
    pub fn new(kind: ExprKind, span: Span) -> Self {
        Self { kind, span }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    Int(i64),
    Float(f64),
    Bool(bool),
    Var(String),
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        left: Box<Expr>,
        op: BinaryOp,
        right: Box<Expr>,
    },
    Call {
        callee: String,
        args: Vec<Expr>,
    },
    Borrow {
        mutable: bool,
        expr: Box<Expr>,
    },
    Deref(Box<Expr>),
    Heap(Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

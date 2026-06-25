use std::collections::HashMap;

use crate::ast::{BinaryOp, EffectSet, Expr, ExprKind, Function, Program, Stmt, Type, UnaryOp};

#[derive(Debug, Clone, PartialEq)]
pub struct MirProgram {
    pub functions: Vec<MirFunction>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MirFunction {
    pub name: String,
    pub params: Vec<MirParam>,
    pub return_type: Type,
    pub effects: EffectSet,
    pub facts: FunctionFacts,
    pub body: Vec<MirStmt>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MirParam {
    pub name: String,
    pub ty: Type,
    pub facts: ParamFacts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FunctionFacts {
    pub may_allocate_heap: bool,
    pub may_observe_io: bool,
    pub may_call_ffi: bool,
    pub may_use_unsafe: bool,
    pub may_mutate_memory: bool,
    pub is_pure: bool,
}

impl FunctionFacts {
    pub fn from_effects(effects: EffectSet) -> Self {
        let may_allocate_heap = effects.contains(EffectSet::HEAP);
        let may_observe_io = effects.contains(EffectSet::IO);
        let may_call_ffi = effects.contains(EffectSet::FFI);
        let may_use_unsafe = effects.contains(EffectSet::UNSAFE);
        let may_mutate_memory = effects.contains(EffectSet::MEM);
        Self {
            may_allocate_heap,
            may_observe_io,
            may_call_ffi,
            may_use_unsafe,
            may_mutate_memory,
            is_pure: !may_allocate_heap
                && !may_observe_io
                && !may_call_ffi
                && !may_use_unsafe
                && !may_mutate_memory,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamFacts {
    pub alias_policy: AliasPolicy,
    pub access: AccessMode,
    pub storage: StorageClass,
}

impl ParamFacts {
    pub fn from_param(ty: &Type, alias: bool) -> Self {
        match ty {
            Type::Ref { mutable, .. } => Self {
                alias_policy: if alias {
                    AliasPolicy::MayAlias
                } else {
                    AliasPolicy::NoAlias
                },
                access: if *mutable {
                    AccessMode::ReadWrite
                } else {
                    AccessMode::ReadOnly
                },
                storage: StorageClass::Reference,
            },
            Type::Heap(_) => Self {
                alias_policy: AliasPolicy::OwnedHeap,
                access: AccessMode::ReadWrite,
                storage: StorageClass::Heap,
            },
            _ => Self {
                alias_policy: AliasPolicy::NotPointer,
                access: AccessMode::ByValue,
                storage: StorageClass::Value,
            },
        }
    }

    pub fn backend_noalias(self) -> bool {
        matches!(
            self.alias_policy,
            AliasPolicy::NoAlias | AliasPolicy::OwnedHeap
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AliasPolicy {
    NotPointer,
    NoAlias,
    MayAlias,
    OwnedHeap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessMode {
    ByValue,
    ReadOnly,
    ReadWrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageClass {
    Value,
    Reference,
    Heap,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MirStmt {
    Let {
        name: String,
        mutable: bool,
        ty: Type,
        init: MirExpr,
    },
    Assign {
        target: MirExpr,
        value: MirExpr,
    },
    Return {
        value: Option<MirExpr>,
    },
    Expr(MirExpr),
    Assume(MirExpr),
    If {
        condition: MirExpr,
        then_body: Vec<MirStmt>,
        else_body: Vec<MirStmt>,
    },
    While {
        condition: MirExpr,
        body: Vec<MirStmt>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct MirExpr {
    pub kind: MirExprKind,
    pub ty: Type,
    pub facts: ExprFacts,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MirExprKind {
    Int(i64),
    Float(f64),
    Bool(bool),
    Local(String),
    Unary {
        op: UnaryOp,
        expr: Box<MirExpr>,
    },
    Binary {
        left: Box<MirExpr>,
        op: BinaryOp,
        right: Box<MirExpr>,
    },
    Call {
        callee: String,
        args: Vec<MirExpr>,
        callee_effects: EffectSet,
    },
    Borrow {
        mutable: bool,
        expr: Box<MirExpr>,
    },
    Deref(Box<MirExpr>),
    HeapAlloc(Box<MirExpr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExprFacts {
    pub may_allocate_heap: bool,
    pub may_observe_io: bool,
    pub may_call_ffi: bool,
    pub may_use_unsafe: bool,
    pub may_mutate_memory: bool,
}

impl ExprFacts {
    pub fn pure() -> Self {
        Self {
            may_allocate_heap: false,
            may_observe_io: false,
            may_call_ffi: false,
            may_use_unsafe: false,
            may_mutate_memory: false,
        }
    }

    pub fn from_effects(effects: EffectSet) -> Self {
        Self {
            may_allocate_heap: effects.contains(EffectSet::HEAP),
            may_observe_io: effects.contains(EffectSet::IO),
            may_call_ffi: effects.contains(EffectSet::FFI),
            may_use_unsafe: effects.contains(EffectSet::UNSAFE),
            may_mutate_memory: effects.contains(EffectSet::MEM),
        }
    }

    pub fn heap_alloc() -> Self {
        Self {
            may_allocate_heap: true,
            ..Self::pure()
        }
    }

    pub fn combine(self, other: Self) -> Self {
        Self {
            may_allocate_heap: self.may_allocate_heap || other.may_allocate_heap,
            may_observe_io: self.may_observe_io || other.may_observe_io,
            may_call_ffi: self.may_call_ffi || other.may_call_ffi,
            may_use_unsafe: self.may_use_unsafe || other.may_use_unsafe,
            may_mutate_memory: self.may_mutate_memory || other.may_mutate_memory,
        }
    }
}

pub fn lower_program(program: &Program) -> MirProgram {
    let functions = program
        .functions
        .iter()
        .map(|function| (function.name.as_str(), function))
        .collect::<HashMap<_, _>>();

    MirProgram {
        functions: program
            .functions
            .iter()
            .map(|function| lower_function(function, &functions))
            .collect(),
    }
}

fn lower_function(function: &Function, functions: &HashMap<&str, &Function>) -> MirFunction {
    let mut ctx = LowerCtx {
        functions,
        scopes: vec![HashMap::new()],
    };
    let params = function
        .params
        .iter()
        .map(|param| {
            ctx.current_scope_mut()
                .insert(param.name.clone(), param.ty.clone());
            MirParam {
                name: param.name.clone(),
                ty: param.ty.clone(),
                facts: ParamFacts::from_param(&param.ty, param.alias),
            }
        })
        .collect::<Vec<_>>();

    MirFunction {
        name: function.name.clone(),
        params,
        return_type: function.return_type.clone(),
        effects: function.effects,
        facts: FunctionFacts::from_effects(function.effects),
        body: lower_block(&mut ctx, &function.body),
    }
}

fn lower_block(ctx: &mut LowerCtx<'_>, statements: &[Stmt]) -> Vec<MirStmt> {
    ctx.scopes.push(HashMap::new());
    let lowered = statements
        .iter()
        .map(|statement| lower_stmt(ctx, statement))
        .collect();
    ctx.scopes.pop();
    lowered
}

fn lower_stmt(ctx: &mut LowerCtx<'_>, statement: &Stmt) -> MirStmt {
    match statement {
        Stmt::Let {
            mutable,
            name,
            ty,
            init,
            ..
        } => {
            let init = lower_expr(ctx, init);
            ctx.current_scope_mut().insert(name.clone(), ty.clone());
            MirStmt::Let {
                name: name.clone(),
                mutable: *mutable,
                ty: ty.clone(),
                init,
            }
        }
        Stmt::Assign { target, value, .. } => MirStmt::Assign {
            target: lower_expr(ctx, target),
            value: lower_expr(ctx, value),
        },
        Stmt::Return { value, .. } => MirStmt::Return {
            value: value.as_ref().map(|value| lower_expr(ctx, value)),
        },
        Stmt::Expr { expr, .. } => MirStmt::Expr(lower_expr(ctx, expr)),
        Stmt::Assume { condition, .. } => MirStmt::Assume(lower_expr(ctx, condition)),
        Stmt::If {
            condition,
            then_body,
            else_body,
            ..
        } => MirStmt::If {
            condition: lower_expr(ctx, condition),
            then_body: lower_block(ctx, then_body),
            else_body: lower_block(ctx, else_body),
        },
        Stmt::While {
            condition, body, ..
        } => MirStmt::While {
            condition: lower_expr(ctx, condition),
            body: lower_block(ctx, body),
        },
    }
}

fn lower_expr(ctx: &LowerCtx<'_>, expr: &Expr) -> MirExpr {
    match &expr.kind {
        ExprKind::Int(value) => MirExpr {
            kind: MirExprKind::Int(*value),
            ty: Type::I32,
            facts: ExprFacts::pure(),
        },
        ExprKind::Float(value) => MirExpr {
            kind: MirExprKind::Float(*value),
            ty: Type::F64,
            facts: ExprFacts::pure(),
        },
        ExprKind::Bool(value) => MirExpr {
            kind: MirExprKind::Bool(*value),
            ty: Type::Bool,
            facts: ExprFacts::pure(),
        },
        ExprKind::Var(name) => MirExpr {
            kind: MirExprKind::Local(name.clone()),
            ty: ctx.lookup(name).cloned().unwrap_or(Type::Void),
            facts: ExprFacts::pure(),
        },
        ExprKind::Unary { op, expr } => {
            let expr = lower_expr(ctx, expr);
            MirExpr {
                ty: expr.ty.clone(),
                facts: expr.facts,
                kind: MirExprKind::Unary {
                    op: *op,
                    expr: Box::new(expr),
                },
            }
        }
        ExprKind::Binary { left, op, right } => {
            let left = lower_expr(ctx, left);
            let right = lower_expr(ctx, right);
            let ty = match op {
                BinaryOp::Eq
                | BinaryOp::Ne
                | BinaryOp::Lt
                | BinaryOp::Le
                | BinaryOp::Gt
                | BinaryOp::Ge
                | BinaryOp::And
                | BinaryOp::Or => Type::Bool,
                _ => left.ty.clone(),
            };
            let facts = left.facts.combine(right.facts);
            MirExpr {
                ty,
                facts,
                kind: MirExprKind::Binary {
                    left: Box::new(left),
                    op: *op,
                    right: Box::new(right),
                },
            }
        }
        ExprKind::Call { callee, args } => {
            let function = ctx.functions.get(callee.as_str());
            let callee_effects = function.map_or_else(EffectSet::pure, |function| function.effects);
            let mut facts = ExprFacts::from_effects(callee_effects);
            let args = args
                .iter()
                .map(|arg| {
                    let arg = lower_expr(ctx, arg);
                    facts = facts.combine(arg.facts);
                    arg
                })
                .collect();
            MirExpr {
                kind: MirExprKind::Call {
                    callee: callee.clone(),
                    args,
                    callee_effects,
                },
                ty: function.map_or(Type::Void, |function| function.return_type.clone()),
                facts,
            }
        }
        ExprKind::Borrow { mutable, expr } => {
            let expr = lower_expr(ctx, expr);
            let ty = Type::Ref {
                mutable: *mutable,
                inner: Box::new(expr.ty.clone()),
            };
            MirExpr {
                ty,
                facts: expr.facts,
                kind: MirExprKind::Borrow {
                    mutable: *mutable,
                    expr: Box::new(expr),
                },
            }
        }
        ExprKind::Deref(expr) => {
            let expr = lower_expr(ctx, expr);
            let ty = match &expr.ty {
                Type::Ref { inner, .. } | Type::Heap(inner) => (**inner).clone(),
                _ => Type::Void,
            };
            MirExpr {
                ty,
                facts: expr.facts,
                kind: MirExprKind::Deref(Box::new(expr)),
            }
        }
        ExprKind::Heap(expr) => {
            let expr = lower_expr(ctx, expr);
            let facts = expr.facts.combine(ExprFacts::heap_alloc());
            let ty = Type::Heap(Box::new(expr.ty.clone()));
            MirExpr {
                ty,
                facts,
                kind: MirExprKind::HeapAlloc(Box::new(expr)),
            }
        }
    }
}

struct LowerCtx<'a> {
    functions: &'a HashMap<&'a str, &'a Function>,
    scopes: Vec<HashMap<String, Type>>,
}

impl LowerCtx<'_> {
    fn current_scope_mut(&mut self) -> &mut HashMap<String, Type> {
        self.scopes.last_mut().expect("lowering has a scope")
    }

    fn lookup(&self, name: &str) -> Option<&Type> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }
}

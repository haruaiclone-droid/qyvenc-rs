use std::collections::{HashMap, HashSet};

use crate::ast::{BinaryOp, EffectSet, Expr, ExprKind, Function, Program, Stmt, Type, UnaryOp};
use crate::diagnostics::{Diagnostic, Span};

pub fn check_program(program: &Program) -> Result<(), Vec<Diagnostic>> {
    let mut checker = Checker {
        program,
        functions: HashMap::new(),
        diagnostics: Vec::new(),
    };
    checker.check();
    if checker.diagnostics.is_empty() {
        Ok(())
    } else {
        Err(checker.diagnostics)
    }
}

struct Checker<'a> {
    program: &'a Program,
    functions: HashMap<&'a str, &'a Function>,
    diagnostics: Vec<Diagnostic>,
}

#[derive(Debug, Clone)]
struct VarInfo {
    ty: Type,
    mutable: bool,
}

#[derive(Debug)]
struct FunctionCtx<'a> {
    function: &'a Function,
    scopes: Vec<HashMap<String, VarInfo>>,
    borrow_scopes: Vec<HashMap<String, BorrowInfo>>,
}

#[derive(Debug, Clone)]
struct BorrowInfo {
    local_name: String,
    mutable: bool,
}

impl<'a> Checker<'a> {
    fn check(&mut self) {
        for function in &self.program.functions {
            if self.functions.insert(&function.name, function).is_some() {
                self.error(
                    function.span,
                    format!("duplicate function `{}`", function.name),
                );
            }
        }

        for function in &self.program.functions {
            self.check_function(function);
        }
    }

    fn check_function(&mut self, function: &'a Function) {
        let mut ctx = FunctionCtx {
            function,
            scopes: vec![HashMap::new()],
            borrow_scopes: vec![HashMap::new()],
        };

        for param in &function.params {
            if param.ty == Type::Void {
                self.error(param.span, "parameter cannot have type `void`");
            }
            if param.alias && !param.ty.is_ref() {
                self.error(param.span, "`alias` is only meaningful for references");
            }
            let inserted = ctx.current_scope_mut().insert(
                param.name.clone(),
                VarInfo {
                    ty: param.ty.clone(),
                    mutable: false,
                },
            );
            if inserted.is_some() {
                self.error(param.span, format!("duplicate parameter `{}`", param.name));
            }
        }

        self.check_block(&mut ctx, &function.body);
    }

    fn check_block(&mut self, ctx: &mut FunctionCtx<'a>, statements: &[Stmt]) {
        ctx.scopes.push(HashMap::new());
        ctx.borrow_scopes.push(HashMap::new());
        for statement in statements {
            self.check_stmt(ctx, statement);
        }
        ctx.borrow_scopes.pop();
        ctx.scopes.pop();
    }

    fn check_stmt(&mut self, ctx: &mut FunctionCtx<'a>, statement: &Stmt) {
        match statement {
            Stmt::Let {
                mutable,
                name,
                ty,
                init,
                span,
            } => {
                if *ty == Type::Void {
                    self.error(*span, "local cannot have type `void`");
                }
                let init_ty = self.check_expr(ctx, init);
                self.expect_type(&init_ty, ty, init.span, "initializer type mismatch");
                if ty.is_ref() {
                    self.check_reference_local_init(ctx, name, init, *span);
                }
                let inserted = ctx.current_scope_mut().insert(
                    name.clone(),
                    VarInfo {
                        ty: ty.clone(),
                        mutable: *mutable,
                    },
                );
                if inserted.is_some() {
                    self.error(*span, format!("duplicate local `{name}`"));
                }
            }
            Stmt::Assign {
                target,
                value,
                span,
            } => {
                if assignment_requires_mem(target) && !ctx.function.effects.contains(EffectSet::MEM)
                {
                    self.error(
                        *span,
                        "assignment through a reference or heap pointer requires `effects(mem)`",
                    );
                }
                let target_ty = self.check_assign_target(ctx, target);
                let value_ty = self.check_expr(ctx, value);
                self.expect_type(&value_ty, &target_ty, *span, "assignment type mismatch");
            }
            Stmt::Return { value, span } => match value {
                Some(value) => {
                    let value_ty = self.check_expr(ctx, value);
                    self.expect_type(
                        &value_ty,
                        &ctx.function.return_type,
                        *span,
                        "return type mismatch",
                    );
                }
                None => {
                    self.expect_type(
                        &Type::Void,
                        &ctx.function.return_type,
                        *span,
                        "return type mismatch",
                    );
                }
            },
            Stmt::Expr { expr, .. } => {
                self.check_expr(ctx, expr);
            }
            Stmt::Assume { condition, span } => {
                let condition_ty = self.check_expr(ctx, condition);
                self.expect_type(
                    &condition_ty,
                    &Type::Bool,
                    condition.span,
                    "`assume` condition must be bool",
                );
                if !ctx.function.effects.contains(EffectSet::UNSAFE) {
                    self.error(
                        *span,
                        "`assume` requires `effects(unsafe)` because false assumptions are undefined behavior",
                    );
                }
            }
            Stmt::If {
                condition,
                then_body,
                else_body,
                ..
            } => {
                let condition_ty = self.check_expr(ctx, condition);
                self.expect_type(
                    &condition_ty,
                    &Type::Bool,
                    condition.span,
                    "condition must be bool",
                );
                self.check_block(ctx, then_body);
                self.check_block(ctx, else_body);
            }
            Stmt::While {
                condition, body, ..
            } => {
                let condition_ty = self.check_expr(ctx, condition);
                self.expect_type(
                    &condition_ty,
                    &Type::Bool,
                    condition.span,
                    "condition must be bool",
                );
                self.check_block(ctx, body);
            }
        }
    }

    fn check_expr(&mut self, ctx: &mut FunctionCtx<'a>, expr: &Expr) -> Type {
        match &expr.kind {
            ExprKind::Int(_) => Type::I32,
            ExprKind::Float(_) => Type::F64,
            ExprKind::Bool(_) => Type::Bool,
            ExprKind::Var(name) => match ctx.lookup(name) {
                Some(info) => info.ty.clone(),
                None => {
                    self.error(expr.span, format!("unknown name `{name}`"));
                    Type::Void
                }
            },
            ExprKind::Unary { op, expr: inner } => {
                let inner_ty = self.check_expr(ctx, inner);
                match op {
                    UnaryOp::Neg if is_numeric(&inner_ty) => inner_ty,
                    UnaryOp::Neg => {
                        self.error(expr.span, "unary `-` requires a numeric value");
                        Type::Void
                    }
                    UnaryOp::Not if inner_ty == Type::Bool => Type::Bool,
                    UnaryOp::Not => {
                        self.error(expr.span, "unary `!` requires a bool");
                        Type::Void
                    }
                }
            }
            ExprKind::Binary { left, op, right } => {
                let left_ty = self.check_expr(ctx, left);
                let right_ty = self.check_expr(ctx, right);
                if matches!(op, BinaryOp::Div | BinaryOp::Rem) {
                    self.check_divisor(ctx, right);
                }
                self.check_binary(*op, &left_ty, &right_ty, expr.span)
            }
            ExprKind::Call { callee, args } => self.check_call(ctx, callee, args, expr.span),
            ExprKind::Borrow {
                mutable,
                expr: borrowed,
            } => {
                let inner = self.check_lvalue(ctx, borrowed, *mutable);
                Type::Ref {
                    mutable: *mutable,
                    inner: Box::new(inner),
                }
            }
            ExprKind::Deref(inner) => match self.check_expr(ctx, inner) {
                Type::Ref { inner, .. } | Type::Heap(inner) => *inner,
                other => {
                    self.error(expr.span, format!("cannot dereference `{other}`"));
                    Type::Void
                }
            },
            ExprKind::Heap(inner) => {
                if !ctx.function.effects.contains(EffectSet::HEAP) {
                    self.error(
                        expr.span,
                        "`heap(...)` requires the enclosing function to declare `effects(heap)`",
                    );
                }
                let inner_ty = self.check_expr(ctx, inner);
                if inner_ty == Type::Void {
                    self.error(expr.span, "cannot allocate `void`");
                }
                Type::Heap(Box::new(inner_ty))
            }
        }
    }

    fn check_call(
        &mut self,
        ctx: &mut FunctionCtx<'a>,
        callee: &str,
        args: &[Expr],
        span: Span,
    ) -> Type {
        let Some(function) = self.functions.get(callee).copied() else {
            self.error(span, format!("unknown function `{callee}`"));
            for arg in args {
                self.check_expr(ctx, arg);
            }
            return Type::Void;
        };

        if !ctx.function.effects.allows(function.effects) {
            let missing = function
                .effects
                .missing_from(ctx.function.effects)
                .join(", ");
            self.error(
                span,
                format!(
                    "effect violation: `{}` requires effects({}), but `{}` declares effects({})",
                    function.name, missing, ctx.function.name, ctx.function.effects
                ),
            );
        }

        if args.len() != function.params.len() {
            self.error(
                span,
                format!(
                    "`{}` expects {} argument(s), got {}",
                    function.name,
                    function.params.len(),
                    args.len()
                ),
            );
        }

        let mut noalias_places = HashSet::new();
        for (index, arg) in args.iter().enumerate() {
            let arg_ty = self.check_expr(ctx, arg);
            let Some(param) = function.params.get(index) else {
                continue;
            };
            self.expect_type(
                &arg_ty,
                &param.ty,
                arg.span,
                &format!("argument {} type mismatch", index + 1),
            );

            if param.ty.is_ref()
                && !param.alias
                && let Some(place) = base_place(arg)
            {
                if let Some(active) = ctx.active_borrow(&place) {
                    self.error(
                        arg.span,
                        format!(
                            "alias violation: `{}` is already held by noalias {} reference `{}`",
                            place,
                            active.kind_name(),
                            active.local_name
                        ),
                    );
                }
                if !noalias_places.insert(place.clone()) {
                    self.error(
                        arg.span,
                        format!(
                            "alias violation: `{}` is passed more than once to noalias reference parameters of `{}`",
                            place, function.name
                        ),
                    );
                }
            }
        }

        function.return_type.clone()
    }

    fn check_reference_local_init(
        &mut self,
        ctx: &mut FunctionCtx<'a>,
        local_name: &str,
        init: &Expr,
        span: Span,
    ) {
        let ExprKind::Borrow { mutable, .. } = &init.kind else {
            self.error(
                span,
                "noalias reference locals must be initialized by a fresh borrow",
            );
            return;
        };

        let Some(place) = base_place(init) else {
            return;
        };
        if let Some(active) = ctx.active_borrow(&place) {
            self.error(
                init.span,
                format!(
                    "alias violation: `{}` is already held by noalias {} reference `{}`",
                    place,
                    active.kind_name(),
                    active.local_name
                ),
            );
            return;
        }
        ctx.current_borrow_scope_mut().insert(
            place,
            BorrowInfo {
                local_name: local_name.to_string(),
                mutable: *mutable,
            },
        );
    }

    fn check_binary(&mut self, op: BinaryOp, left_ty: &Type, right_ty: &Type, span: Span) -> Type {
        match op {
            BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => {
                if left_ty == right_ty && is_numeric(left_ty) {
                    left_ty.clone()
                } else {
                    self.error(span, "arithmetic operands must have the same numeric type");
                    Type::Void
                }
            }
            BinaryOp::Rem => {
                if left_ty == right_ty && is_integer(left_ty) {
                    left_ty.clone()
                } else {
                    self.error(span, "remainder operands must have the same integer type");
                    Type::Void
                }
            }
            BinaryOp::Eq | BinaryOp::Ne => {
                if left_ty == right_ty && *left_ty != Type::Void {
                    Type::Bool
                } else {
                    self.error(span, "equality operands must have the same non-void type");
                    Type::Void
                }
            }
            BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge => {
                if left_ty == right_ty && is_numeric(left_ty) {
                    Type::Bool
                } else {
                    self.error(span, "comparison operands must have the same numeric type");
                    Type::Void
                }
            }
            BinaryOp::And | BinaryOp::Or => {
                if *left_ty == Type::Bool && *right_ty == Type::Bool {
                    Type::Bool
                } else {
                    self.error(span, "logical operands must be bool");
                    Type::Void
                }
            }
        }
    }

    fn check_divisor(&mut self, ctx: &FunctionCtx<'a>, divisor: &Expr) {
        if is_zero_literal(divisor) {
            self.error(divisor.span, "division or remainder by literal zero");
            return;
        }
        if is_nonzero_literal(divisor) {
            return;
        }
        if !ctx.function.effects.contains(EffectSet::UNSAFE) {
            self.error(
                divisor.span,
                "division or remainder with a dynamic divisor requires `effects(unsafe)`",
            );
        }
    }

    fn check_assign_target(&mut self, ctx: &mut FunctionCtx<'a>, target: &Expr) -> Type {
        match &target.kind {
            ExprKind::Var(name) => match ctx.lookup(name) {
                Some(info) if info.mutable => info.ty.clone(),
                Some(_) => {
                    self.error(target.span, format!("cannot assign to immutable `{name}`"));
                    Type::Void
                }
                None => {
                    self.error(target.span, format!("unknown name `{name}`"));
                    Type::Void
                }
            },
            ExprKind::Deref(inner) => match self.check_expr(ctx, inner) {
                Type::Ref {
                    mutable: true,
                    inner,
                } => *inner,
                Type::Ref { mutable: false, .. } => {
                    self.error(target.span, "cannot assign through immutable reference");
                    Type::Void
                }
                Type::Heap(inner) => *inner,
                other => {
                    self.error(target.span, format!("cannot assign through `{other}`"));
                    Type::Void
                }
            },
            _ => {
                self.error(target.span, "assignment target must be a place");
                Type::Void
            }
        }
    }

    fn check_lvalue(&mut self, ctx: &mut FunctionCtx<'a>, expr: &Expr, require_mut: bool) -> Type {
        match &expr.kind {
            ExprKind::Var(name) => match ctx.lookup(name) {
                Some(info) if !require_mut || info.mutable => info.ty.clone(),
                Some(_) => {
                    self.error(
                        expr.span,
                        format!("cannot mutably borrow immutable `{name}`"),
                    );
                    info_or_void(ctx.lookup(name))
                }
                None => {
                    self.error(expr.span, format!("unknown name `{name}`"));
                    Type::Void
                }
            },
            ExprKind::Deref(_) => self.check_assign_target(ctx, expr),
            _ => {
                self.error(expr.span, "borrow target must be a place");
                Type::Void
            }
        }
    }

    fn expect_type(&mut self, found: &Type, expected: &Type, span: Span, message: &str) {
        if found != expected {
            self.error(
                span,
                format!("{message}: expected `{expected}`, found `{found}`"),
            );
        }
    }

    fn error(&mut self, span: Span, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic::new(span, message));
    }
}

impl BorrowInfo {
    fn kind_name(&self) -> &'static str {
        if self.mutable { "mutable" } else { "immutable" }
    }
}

impl FunctionCtx<'_> {
    fn current_scope_mut(&mut self) -> &mut HashMap<String, VarInfo> {
        self.scopes
            .last_mut()
            .expect("function has at least one scope")
    }

    fn current_borrow_scope_mut(&mut self) -> &mut HashMap<String, BorrowInfo> {
        self.borrow_scopes
            .last_mut()
            .expect("function has at least one borrow scope")
    }

    fn lookup(&self, name: &str) -> Option<&VarInfo> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    fn active_borrow(&self, place: &str) -> Option<&BorrowInfo> {
        self.borrow_scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(place))
    }
}

fn info_or_void(info: Option<&VarInfo>) -> Type {
    info.map_or(Type::Void, |info| info.ty.clone())
}

fn base_place(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Var(name) => Some(name.clone()),
        ExprKind::Borrow { expr, .. } => base_place(expr),
        ExprKind::Deref(expr) => base_place(expr),
        _ => None,
    }
}

fn assignment_requires_mem(expr: &Expr) -> bool {
    matches!(expr.kind, ExprKind::Deref(_))
}

fn is_zero_literal(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(value) => *value == 0,
        ExprKind::Float(value) => *value == 0.0,
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr,
        } => is_zero_literal(expr),
        _ => false,
    }
}

fn is_nonzero_literal(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Int(value) => *value != 0,
        ExprKind::Float(value) => *value != 0.0,
        ExprKind::Unary {
            op: UnaryOp::Neg,
            expr,
        } => is_nonzero_literal(expr),
        _ => false,
    }
}

fn is_numeric(ty: &Type) -> bool {
    matches!(ty, Type::I32 | Type::I64 | Type::F64)
}

fn is_integer(ty: &Type) -> bool {
    matches!(ty, Type::I32 | Type::I64)
}

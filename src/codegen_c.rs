use std::collections::{HashMap, HashSet};

use crate::ast::{BinaryOp, Expr, ExprKind, Function, Program, Stmt, Type, UnaryOp};

pub fn emit_program(program: &Program) -> String {
    let functions = program
        .functions
        .iter()
        .map(|function| (function.name.as_str(), function))
        .collect::<HashMap<_, _>>();
    let heap_types = collect_heap_types(program, &functions);

    let mut out = String::new();
    out.push_str("#include <stdbool.h>\n");
    out.push_str("#include <stdint.h>\n");
    out.push_str("#include <stdlib.h>\n\n");
    emit_heap_helpers(&mut out, &heap_types);

    for function in &program.functions {
        out.push_str(&emit_signature(function));
        out.push_str(";\n");
    }
    out.push('\n');

    for function in &program.functions {
        emit_function(&mut out, function, &functions);
        out.push('\n');
    }

    out
}

fn emit_heap_helpers(out: &mut String, heap_types: &HashSet<Type>) {
    if heap_types.contains(&Type::I32) {
        out.push_str("static inline int32_t *qyvenc_heap_i32(int32_t value) {\n");
        out.push_str("    int32_t *ptr = (int32_t *)malloc(sizeof(int32_t));\n");
        out.push_str("    *ptr = value;\n");
        out.push_str("    return ptr;\n");
        out.push_str("}\n\n");
    }
    if heap_types.contains(&Type::I64) {
        out.push_str("static inline int64_t *qyvenc_heap_i64(int64_t value) {\n");
        out.push_str("    int64_t *ptr = (int64_t *)malloc(sizeof(int64_t));\n");
        out.push_str("    *ptr = value;\n");
        out.push_str("    return ptr;\n");
        out.push_str("}\n\n");
    }
    if heap_types.contains(&Type::F64) {
        out.push_str("static inline double *qyvenc_heap_f64(double value) {\n");
        out.push_str("    double *ptr = (double *)malloc(sizeof(double));\n");
        out.push_str("    *ptr = value;\n");
        out.push_str("    return ptr;\n");
        out.push_str("}\n\n");
    }
    if heap_types.contains(&Type::Bool) {
        out.push_str("static inline bool *qyvenc_heap_bool(bool value) {\n");
        out.push_str("    bool *ptr = (bool *)malloc(sizeof(bool));\n");
        out.push_str("    *ptr = value;\n");
        out.push_str("    return ptr;\n");
        out.push_str("}\n\n");
    }
}

fn emit_function(out: &mut String, function: &Function, functions: &HashMap<&str, &Function>) {
    out.push_str(&emit_signature(function));
    out.push_str(" {\n");

    let mut ctx = EmitCtx {
        functions,
        scopes: vec![HashMap::new()],
    };
    for param in &function.params {
        ctx.current_scope_mut()
            .insert(param.name.clone(), param.ty.clone());
    }

    for statement in &function.body {
        emit_stmt(out, &mut ctx, statement, 1);
    }

    out.push_str("}\n");
}

fn collect_heap_types(program: &Program, functions: &HashMap<&str, &Function>) -> HashSet<Type> {
    let mut heap_types = HashSet::new();
    for function in &program.functions {
        let mut ctx = EmitCtx {
            functions,
            scopes: vec![HashMap::new()],
        };
        for param in &function.params {
            ctx.current_scope_mut()
                .insert(param.name.clone(), param.ty.clone());
        }
        for statement in &function.body {
            collect_heap_types_stmt(&mut ctx, statement, &mut heap_types);
        }
    }
    heap_types
}

fn collect_heap_types_stmt(
    ctx: &mut EmitCtx<'_>,
    statement: &Stmt,
    heap_types: &mut HashSet<Type>,
) {
    match statement {
        Stmt::Let { name, ty, init, .. } => {
            collect_heap_types_expr(ctx, init, heap_types);
            ctx.current_scope_mut().insert(name.clone(), ty.clone());
        }
        Stmt::Assign { target, value, .. } => {
            collect_heap_types_expr(ctx, target, heap_types);
            collect_heap_types_expr(ctx, value, heap_types);
        }
        Stmt::Return { value, .. } => {
            if let Some(value) = value {
                collect_heap_types_expr(ctx, value, heap_types);
            }
        }
        Stmt::Expr { expr, .. } => collect_heap_types_expr(ctx, expr, heap_types),
        Stmt::If {
            condition,
            then_body,
            else_body,
            ..
        } => {
            collect_heap_types_expr(ctx, condition, heap_types);
            ctx.scopes.push(HashMap::new());
            for statement in then_body {
                collect_heap_types_stmt(ctx, statement, heap_types);
            }
            ctx.scopes.pop();
            ctx.scopes.push(HashMap::new());
            for statement in else_body {
                collect_heap_types_stmt(ctx, statement, heap_types);
            }
            ctx.scopes.pop();
        }
        Stmt::While {
            condition, body, ..
        } => {
            collect_heap_types_expr(ctx, condition, heap_types);
            ctx.scopes.push(HashMap::new());
            for statement in body {
                collect_heap_types_stmt(ctx, statement, heap_types);
            }
            ctx.scopes.pop();
        }
    }
}

fn collect_heap_types_expr(ctx: &EmitCtx<'_>, expr: &Expr, heap_types: &mut HashSet<Type>) {
    match &expr.kind {
        ExprKind::Unary { expr, .. } => collect_heap_types_expr(ctx, expr, heap_types),
        ExprKind::Binary { left, right, .. } => {
            collect_heap_types_expr(ctx, left, heap_types);
            collect_heap_types_expr(ctx, right, heap_types);
        }
        ExprKind::Call { args, .. } => {
            for arg in args {
                collect_heap_types_expr(ctx, arg, heap_types);
            }
        }
        ExprKind::Borrow { expr, .. } | ExprKind::Deref(expr) => {
            collect_heap_types_expr(ctx, expr, heap_types);
        }
        ExprKind::Heap(expr) => {
            collect_heap_types_expr(ctx, expr, heap_types);
            heap_types.insert(expr_type(ctx, expr));
        }
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Var(_) => {}
    }
}

fn emit_signature(function: &Function) -> String {
    let params = if function.params.is_empty() {
        "void".to_string()
    } else {
        function
            .params
            .iter()
            .map(emit_param)
            .collect::<Vec<_>>()
            .join(", ")
    };

    format!(
        "{} {}({params})",
        c_type(&function.return_type),
        function.name
    )
}

fn emit_param(param: &crate::ast::Param) -> String {
    match &param.ty {
        Type::Ref { mutable, inner } => format!(
            "{}{} *{}{}",
            if *mutable { "" } else { "const " },
            c_type(inner),
            if param.alias { "" } else { "restrict " },
            param.name
        ),
        other => format!("{} {}", c_type(other), param.name),
    }
}

fn emit_stmt(out: &mut String, ctx: &mut EmitCtx<'_>, statement: &Stmt, indent: usize) {
    let pad = "    ".repeat(indent);
    match statement {
        Stmt::Let { name, ty, init, .. } => {
            out.push_str(&format!(
                "{pad}{} {name} = {};\n",
                c_type(ty),
                emit_expr(ctx, init)
            ));
            ctx.current_scope_mut().insert(name.clone(), ty.clone());
        }
        Stmt::Assign { target, value, .. } => {
            out.push_str(&format!(
                "{pad}{} = {};\n",
                emit_expr(ctx, target),
                emit_expr(ctx, value)
            ));
        }
        Stmt::Return { value, .. } => {
            if let Some(value) = value {
                out.push_str(&format!("{pad}return {};\n", emit_expr(ctx, value)));
            } else {
                out.push_str(&format!("{pad}return;\n"));
            }
        }
        Stmt::Expr { expr, .. } => {
            out.push_str(&format!("{pad}{};\n", emit_expr(ctx, expr)));
        }
        Stmt::If {
            condition,
            then_body,
            else_body,
            ..
        } => {
            out.push_str(&format!("{pad}if ({}) {{\n", emit_expr(ctx, condition)));
            ctx.scopes.push(HashMap::new());
            for statement in then_body {
                emit_stmt(out, ctx, statement, indent + 1);
            }
            ctx.scopes.pop();
            if else_body.is_empty() {
                out.push_str(&format!("{pad}}}\n"));
            } else {
                out.push_str(&format!("{pad}}} else {{\n"));
                ctx.scopes.push(HashMap::new());
                for statement in else_body {
                    emit_stmt(out, ctx, statement, indent + 1);
                }
                ctx.scopes.pop();
                out.push_str(&format!("{pad}}}\n"));
            }
        }
        Stmt::While {
            condition, body, ..
        } => {
            out.push_str(&format!("{pad}while ({}) {{\n", emit_expr(ctx, condition)));
            ctx.scopes.push(HashMap::new());
            for statement in body {
                emit_stmt(out, ctx, statement, indent + 1);
            }
            ctx.scopes.pop();
            out.push_str(&format!("{pad}}}\n"));
        }
    }
}

fn emit_expr(ctx: &EmitCtx<'_>, expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::Int(value) => value.to_string(),
        ExprKind::Float(value) => value.to_string(),
        ExprKind::Bool(value) => value.to_string(),
        ExprKind::Var(name) => name.clone(),
        ExprKind::Unary { op, expr } => {
            let op = match op {
                UnaryOp::Neg => "-",
                UnaryOp::Not => "!",
            };
            format!("({op}{})", emit_expr(ctx, expr))
        }
        ExprKind::Binary { left, op, right } => format!(
            "({} {} {})",
            emit_expr(ctx, left),
            c_binary_op(*op),
            emit_expr(ctx, right)
        ),
        ExprKind::Call { callee, args } => format!(
            "{}({})",
            callee,
            args.iter()
                .map(|arg| emit_expr(ctx, arg))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        ExprKind::Borrow { expr, .. } => format!("(&{})", emit_expr(ctx, expr)),
        ExprKind::Deref(expr) => format!("(*{})", emit_expr(ctx, expr)),
        ExprKind::Heap(expr) => {
            let ty = expr_type(ctx, expr);
            let helper = match ty {
                Type::I32 => "qyvenc_heap_i32",
                Type::I64 => "qyvenc_heap_i64",
                Type::F64 => "qyvenc_heap_f64",
                Type::Bool => "qyvenc_heap_bool",
                _ => "qyvenc_heap_i32",
            };
            format!("{helper}({})", emit_expr(ctx, expr))
        }
    }
}

fn expr_type(ctx: &EmitCtx<'_>, expr: &Expr) -> Type {
    match &expr.kind {
        ExprKind::Int(_) => Type::I32,
        ExprKind::Float(_) => Type::F64,
        ExprKind::Bool(_) => Type::Bool,
        ExprKind::Var(name) => ctx.lookup(name).cloned().unwrap_or(Type::Void),
        ExprKind::Unary { expr, .. } => expr_type(ctx, expr),
        ExprKind::Binary { left, op, .. } => match op {
            BinaryOp::Eq
            | BinaryOp::Ne
            | BinaryOp::Lt
            | BinaryOp::Le
            | BinaryOp::Gt
            | BinaryOp::Ge
            | BinaryOp::And
            | BinaryOp::Or => Type::Bool,
            _ => expr_type(ctx, left),
        },
        ExprKind::Call { callee, .. } => ctx
            .functions
            .get(callee.as_str())
            .map_or(Type::Void, |function| function.return_type.clone()),
        ExprKind::Borrow { mutable, expr } => Type::Ref {
            mutable: *mutable,
            inner: Box::new(expr_type(ctx, expr)),
        },
        ExprKind::Deref(expr) => match expr_type(ctx, expr) {
            Type::Ref { inner, .. } | Type::Heap(inner) => *inner,
            _ => Type::Void,
        },
        ExprKind::Heap(expr) => Type::Heap(Box::new(expr_type(ctx, expr))),
    }
}

fn c_binary_op(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "+",
        BinaryOp::Sub => "-",
        BinaryOp::Mul => "*",
        BinaryOp::Div => "/",
        BinaryOp::Rem => "%",
        BinaryOp::Eq => "==",
        BinaryOp::Ne => "!=",
        BinaryOp::Lt => "<",
        BinaryOp::Le => "<=",
        BinaryOp::Gt => ">",
        BinaryOp::Ge => ">=",
        BinaryOp::And => "&&",
        BinaryOp::Or => "||",
    }
}

fn c_type(ty: &Type) -> String {
    match ty {
        Type::I32 => "int32_t".to_string(),
        Type::I64 => "int64_t".to_string(),
        Type::F64 => "double".to_string(),
        Type::Bool => "bool".to_string(),
        Type::Void => "void".to_string(),
        Type::Ref { mutable, inner } => format!(
            "{}{} *restrict",
            if *mutable { "" } else { "const " },
            c_type(inner)
        ),
        Type::Heap(inner) => format!("{} *", c_type(inner)),
    }
}

struct EmitCtx<'a> {
    functions: &'a HashMap<&'a str, &'a Function>,
    scopes: Vec<HashMap<String, Type>>,
}

impl EmitCtx<'_> {
    fn current_scope_mut(&mut self) -> &mut HashMap<String, Type> {
        self.scopes.last_mut().expect("emitter has a scope")
    }

    fn lookup(&self, name: &str) -> Option<&Type> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }
}

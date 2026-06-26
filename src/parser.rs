use crate::ast::{
    BinaryOp, EffectSet, Expr, ExprKind, Function, Param, Program, Stmt, Type, UnaryOp,
};
use crate::diagnostics::{Diagnostic, Span};
use crate::lexer::{Keyword, Symbol, Token, TokenKind};

pub fn parse(_source_name: &str, tokens: &[Token]) -> Result<Program, Vec<Diagnostic>> {
    let mut parser = Parser {
        tokens,
        index: 0,
        diagnostics: Vec::new(),
    };
    let program = parser.parse_program();
    if parser.diagnostics.is_empty() {
        Ok(program)
    } else {
        Err(parser.diagnostics)
    }
}

struct Parser<'a> {
    tokens: &'a [Token],
    index: usize,
    diagnostics: Vec<Diagnostic>,
}

impl Parser<'_> {
    fn parse_program(&mut self) -> Program {
        let mut functions = Vec::new();
        while !self.at_eof() {
            if self.check_keyword(Keyword::Fn) {
                functions.push(self.parse_function());
            } else {
                let token = self.peek().clone();
                self.error(token.span, "expected function declaration");
                self.advance();
            }
        }
        Program { functions }
    }

    fn parse_function(&mut self) -> Function {
        let start = self.expect_keyword(Keyword::Fn, "expected `fn`").start;
        let (name, name_span) = self.expect_ident("expected function name");
        self.expect_symbol(Symbol::LParen, "expected `(` after function name");

        let mut params = Vec::new();
        if !self.check_symbol(Symbol::RParen) {
            loop {
                params.push(self.parse_param());
                if !self.consume_symbol(Symbol::Comma) {
                    break;
                }
            }
        }
        self.expect_symbol(Symbol::RParen, "expected `)` after parameters");
        self.expect_symbol(Symbol::Arrow, "expected `->` before return type");
        let return_type = self.parse_type();
        let effects = self.parse_effects();
        let (body, end) = self.parse_block();

        Function {
            name,
            params,
            return_type,
            effects,
            body,
            span: Span::new(start, end.max(name_span.end)),
        }
    }

    fn parse_param(&mut self) -> Param {
        let alias = self.consume_keyword(Keyword::Alias);
        let start = self
            .previous_span()
            .map_or(self.peek().span.start, |span| span.start);
        let (name, name_span) = self.expect_ident("expected parameter name");
        self.expect_symbol(Symbol::Colon, "expected `:` after parameter name");
        let ty = self.parse_type();
        Param {
            name,
            ty,
            alias,
            span: Span::new(start, name_span.end),
        }
    }

    fn parse_effects(&mut self) -> EffectSet {
        self.expect_keyword(
            Keyword::Effects,
            "expected explicit `effects(...)` declaration",
        );
        self.expect_symbol(Symbol::LParen, "expected `(` after `effects`");

        let mut effects = EffectSet::empty();
        let mut saw_effect = false;
        let mut saw_pure = false;
        loop {
            let token = self.peek().clone();
            match token.kind {
                TokenKind::Keyword(Keyword::Pure) => {
                    saw_effect = true;
                    saw_pure = true;
                    self.advance();
                }
                TokenKind::Keyword(Keyword::Io) => {
                    saw_effect = true;
                    effects.insert(EffectSet::IO);
                    self.advance();
                }
                TokenKind::Keyword(Keyword::Heap) => {
                    saw_effect = true;
                    effects.insert(EffectSet::HEAP);
                    self.advance();
                }
                TokenKind::Keyword(Keyword::Ffi) => {
                    saw_effect = true;
                    effects.insert(EffectSet::FFI);
                    self.advance();
                }
                TokenKind::Keyword(Keyword::Unsafe) => {
                    saw_effect = true;
                    effects.insert(EffectSet::UNSAFE);
                    self.advance();
                }
                TokenKind::Keyword(Keyword::Mem) => {
                    saw_effect = true;
                    effects.insert(EffectSet::MEM);
                    self.advance();
                }
                _ => {
                    self.error(token.span, "expected effect name");
                    break;
                }
            }

            if !self.consume_symbol(Symbol::Comma) {
                break;
            }
        }

        if !saw_effect {
            self.error(self.peek().span, "effect list cannot be empty");
        }
        if saw_pure && effects != EffectSet::pure() {
            self.error(
                self.peek().span,
                "`pure` cannot be combined with other effects",
            );
        }
        self.expect_symbol(Symbol::RParen, "expected `)` after effects");
        effects
    }

    fn parse_block(&mut self) -> (Vec<Stmt>, usize) {
        self.expect_symbol(Symbol::LBrace, "expected `{` to start block");
        let mut statements = Vec::new();
        while !self.at_eof() && !self.check_symbol(Symbol::RBrace) {
            statements.push(self.parse_stmt());
        }
        let end = self
            .expect_symbol(Symbol::RBrace, "expected `}` after block")
            .end;
        (statements, end)
    }

    fn parse_stmt(&mut self) -> Stmt {
        if self.consume_keyword(Keyword::Let) {
            return self.parse_let();
        }
        if self.consume_keyword(Keyword::Return) {
            return self.parse_return();
        }
        if self.consume_keyword(Keyword::Assume) {
            return self.parse_assume();
        }
        if self.consume_keyword(Keyword::If) {
            return self.parse_if();
        }
        if self.consume_keyword(Keyword::While) {
            return self.parse_while();
        }

        let expr = self.parse_expr();
        if self.consume_symbol(Symbol::Eq) {
            let value = self.parse_expr();
            let end = self
                .expect_symbol(Symbol::Semicolon, "expected `;` after assignment")
                .end;
            let span = expr.span.join(Span::new(value.span.start, end));
            Stmt::Assign {
                target: expr,
                value,
                span,
            }
        } else {
            let end = self
                .expect_symbol(Symbol::Semicolon, "expected `;` after expression")
                .end;
            let span = Span::new(expr.span.start, end);
            Stmt::Expr { expr, span }
        }
    }

    fn parse_let(&mut self) -> Stmt {
        let start = self
            .previous_span()
            .map_or(self.peek().span.start, |span| span.start);
        let mutable = self.consume_keyword(Keyword::Mut);
        let (name, _) = self.expect_ident("expected local name");
        self.expect_symbol(Symbol::Colon, "expected `:` after local name");
        let ty = self.parse_type();
        self.expect_symbol(Symbol::Eq, "expected initializer");
        let init = self.parse_expr();
        let end = self
            .expect_symbol(Symbol::Semicolon, "expected `;` after local")
            .end;
        Stmt::Let {
            mutable,
            name,
            ty,
            init,
            span: Span::new(start, end),
        }
    }

    fn parse_return(&mut self) -> Stmt {
        let start = self
            .previous_span()
            .map_or(self.peek().span.start, |span| span.start);
        if self.consume_symbol(Symbol::Semicolon) {
            return Stmt::Return {
                value: None,
                span: Span::new(start, self.previous_span().unwrap().end),
            };
        }
        let value = self.parse_expr();
        let end = self
            .expect_symbol(Symbol::Semicolon, "expected `;` after return")
            .end;
        Stmt::Return {
            value: Some(value),
            span: Span::new(start, end),
        }
    }

    fn parse_assume(&mut self) -> Stmt {
        let start = self
            .previous_span()
            .map_or(self.peek().span.start, |span| span.start);
        self.expect_symbol(Symbol::LParen, "expected `(` after `assume`");
        let condition = self.parse_expr();
        self.expect_symbol(Symbol::RParen, "expected `)` after assume condition");
        let end = self
            .expect_symbol(Symbol::Semicolon, "expected `;` after assume")
            .end;
        Stmt::Assume {
            condition,
            span: Span::new(start, end),
        }
    }

    fn parse_if(&mut self) -> Stmt {
        let start = self
            .previous_span()
            .map_or(self.peek().span.start, |span| span.start);
        let condition = self.parse_expr();
        let (then_body, then_end) = self.parse_block();
        let (else_body, end) = if self.consume_keyword(Keyword::Else) {
            self.parse_block()
        } else {
            (Vec::new(), then_end)
        };
        Stmt::If {
            condition,
            then_body,
            else_body,
            span: Span::new(start, end),
        }
    }

    fn parse_while(&mut self) -> Stmt {
        let start = self
            .previous_span()
            .map_or(self.peek().span.start, |span| span.start);
        let condition = self.parse_expr();
        let (body, end) = self.parse_block();
        Stmt::While {
            condition,
            body,
            span: Span::new(start, end),
        }
    }

    fn parse_type(&mut self) -> Type {
        if self.consume_symbol(Symbol::Amp) {
            let mutable = self.consume_keyword(Keyword::Mut);
            let inner = self.parse_type();
            return Type::Ref {
                mutable,
                inner: Box::new(inner),
            };
        }
        if self.consume_keyword(Keyword::Heap) {
            self.expect_symbol(Symbol::Lt, "expected `<` after `heap`");
            let inner = self.parse_type();
            self.expect_symbol(Symbol::Gt, "expected `>` after heap type");
            return Type::Heap(Box::new(inner));
        }

        let token = self.peek().clone();
        match token.kind {
            TokenKind::Keyword(Keyword::I32) => {
                self.advance();
                Type::I32
            }
            TokenKind::Keyword(Keyword::I64) => {
                self.advance();
                Type::I64
            }
            TokenKind::Keyword(Keyword::F64) => {
                self.advance();
                Type::F64
            }
            TokenKind::Keyword(Keyword::Bool) => {
                self.advance();
                Type::Bool
            }
            TokenKind::Keyword(Keyword::Void) => {
                self.advance();
                Type::Void
            }
            _ => {
                self.error(token.span, "expected type");
                self.advance();
                Type::Void
            }
        }
    }

    fn parse_expr(&mut self) -> Expr {
        self.parse_binary(0)
    }

    fn parse_binary(&mut self, min_prec: u8) -> Expr {
        let mut left = self.parse_prefix();
        while let Some((op, prec)) = self.current_binary_op() {
            if prec < min_prec {
                break;
            }
            self.advance();
            let right = self.parse_binary(prec + 1);
            let span = left.span.join(right.span);
            left = Expr::new(
                ExprKind::Binary {
                    left: Box::new(left),
                    op,
                    right: Box::new(right),
                },
                span,
            );
        }
        left
    }

    fn parse_prefix(&mut self) -> Expr {
        let token = self.peek().clone();
        match token.kind {
            TokenKind::Symbol(Symbol::Minus) => {
                self.advance();
                let expr = self.parse_prefix();
                let span = token.span.join(expr.span);
                Expr::new(
                    ExprKind::Unary {
                        op: UnaryOp::Neg,
                        expr: Box::new(expr),
                    },
                    span,
                )
            }
            TokenKind::Symbol(Symbol::Bang) => {
                self.advance();
                let expr = self.parse_prefix();
                let span = token.span.join(expr.span);
                Expr::new(
                    ExprKind::Unary {
                        op: UnaryOp::Not,
                        expr: Box::new(expr),
                    },
                    span,
                )
            }
            TokenKind::Symbol(Symbol::Star) => {
                self.advance();
                let expr = self.parse_prefix();
                let span = token.span.join(expr.span);
                Expr::new(ExprKind::Deref(Box::new(expr)), span)
            }
            TokenKind::Symbol(Symbol::Amp) => {
                self.advance();
                let mutable = self.consume_keyword(Keyword::Mut);
                let expr = self.parse_prefix();
                let span = token.span.join(expr.span);
                Expr::new(
                    ExprKind::Borrow {
                        mutable,
                        expr: Box::new(expr),
                    },
                    span,
                )
            }
            TokenKind::Keyword(Keyword::Heap) => {
                self.advance();
                self.expect_symbol(Symbol::LParen, "expected `(` after `heap`");
                let value = self.parse_expr();
                let end = self
                    .expect_symbol(Symbol::RParen, "expected `)` after heap value")
                    .end;
                Expr::new(
                    ExprKind::Heap(Box::new(value)),
                    Span::new(token.span.start, end),
                )
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Expr {
        let token = self.peek().clone();
        match token.kind {
            TokenKind::Int(value) => {
                self.advance();
                Expr::new(ExprKind::Int(value), token.span)
            }
            TokenKind::Float(value) => {
                self.advance();
                Expr::new(ExprKind::Float(value), token.span)
            }
            TokenKind::Keyword(Keyword::True) => {
                self.advance();
                Expr::new(ExprKind::Bool(true), token.span)
            }
            TokenKind::Keyword(Keyword::False) => {
                self.advance();
                Expr::new(ExprKind::Bool(false), token.span)
            }
            TokenKind::Ident(name) => {
                self.advance();
                if self.consume_symbol(Symbol::LParen) {
                    let mut args = Vec::new();
                    if !self.check_symbol(Symbol::RParen) {
                        loop {
                            args.push(self.parse_expr());
                            if !self.consume_symbol(Symbol::Comma) {
                                break;
                            }
                        }
                    }
                    let end = self
                        .expect_symbol(Symbol::RParen, "expected `)` after call")
                        .end;
                    Expr::new(
                        ExprKind::Call { callee: name, args },
                        Span::new(token.span.start, end),
                    )
                } else {
                    Expr::new(ExprKind::Var(name), token.span)
                }
            }
            TokenKind::Symbol(Symbol::LParen) => {
                self.advance();
                let expr = self.parse_expr();
                self.expect_symbol(Symbol::RParen, "expected `)` after expression");
                expr
            }
            _ => {
                self.error(token.span, "expected expression");
                self.advance();
                Expr::new(ExprKind::Int(0), token.span)
            }
        }
    }

    fn current_binary_op(&self) -> Option<(BinaryOp, u8)> {
        match self.peek().kind {
            TokenKind::Symbol(Symbol::PipePipe) => Some((BinaryOp::Or, 1)),
            TokenKind::Symbol(Symbol::AmpAmp) => Some((BinaryOp::And, 2)),
            TokenKind::Symbol(Symbol::EqEq) => Some((BinaryOp::Eq, 3)),
            TokenKind::Symbol(Symbol::BangEq) => Some((BinaryOp::Ne, 3)),
            TokenKind::Symbol(Symbol::Lt) => Some((BinaryOp::Lt, 4)),
            TokenKind::Symbol(Symbol::Le) => Some((BinaryOp::Le, 4)),
            TokenKind::Symbol(Symbol::Gt) => Some((BinaryOp::Gt, 4)),
            TokenKind::Symbol(Symbol::Ge) => Some((BinaryOp::Ge, 4)),
            TokenKind::Symbol(Symbol::Plus) => Some((BinaryOp::Add, 5)),
            TokenKind::Symbol(Symbol::Minus) => Some((BinaryOp::Sub, 5)),
            TokenKind::Symbol(Symbol::Star) => Some((BinaryOp::Mul, 6)),
            TokenKind::Symbol(Symbol::Slash) => Some((BinaryOp::Div, 6)),
            TokenKind::Symbol(Symbol::Percent) => Some((BinaryOp::Rem, 6)),
            _ => None,
        }
    }

    fn consume_keyword(&mut self, keyword: Keyword) -> bool {
        if self.check_keyword(keyword) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn check_keyword(&self, keyword: Keyword) -> bool {
        matches!(self.peek().kind, TokenKind::Keyword(found) if found == keyword)
    }

    fn expect_keyword(&mut self, keyword: Keyword, message: &str) -> Span {
        if self.consume_keyword(keyword) {
            self.previous_span().unwrap()
        } else {
            let span = self.peek().span;
            self.error(span, message);
            span
        }
    }

    fn consume_symbol(&mut self, symbol: Symbol) -> bool {
        if self.check_symbol(symbol) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn check_symbol(&self, symbol: Symbol) -> bool {
        matches!(self.peek().kind, TokenKind::Symbol(found) if found == symbol)
    }

    fn expect_symbol(&mut self, symbol: Symbol, message: &str) -> Span {
        if self.consume_symbol(symbol) {
            self.previous_span().unwrap()
        } else {
            let span = self.peek().span;
            self.error(span, message);
            span
        }
    }

    fn expect_ident(&mut self, message: &str) -> (String, Span) {
        let token = self.peek().clone();
        match token.kind {
            TokenKind::Ident(name) => {
                self.advance();
                (name, token.span)
            }
            _ => {
                self.error(token.span, message);
                self.advance();
                ("<error>".to_string(), token.span)
            }
        }
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.index]
    }

    fn advance(&mut self) {
        if !self.at_eof() {
            self.index += 1;
        }
    }

    fn previous_span(&self) -> Option<Span> {
        self.index
            .checked_sub(1)
            .and_then(|index| self.tokens.get(index))
            .map(|token| token.span)
    }

    fn error(&mut self, span: Span, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic::new(span, message));
    }
}

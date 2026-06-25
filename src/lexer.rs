use crate::diagnostics::{Diagnostic, Span};

#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Ident(String),
    Int(i64),
    Float(f64),
    Keyword(Keyword),
    Symbol(Symbol),
    Eof,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    Alias,
    Assume,
    Bool,
    Effects,
    Else,
    F64,
    False,
    Ffi,
    Fn,
    Heap,
    I32,
    I64,
    If,
    Io,
    Let,
    Mem,
    Mut,
    Pure,
    Return,
    True,
    Unsafe,
    Void,
    While,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    Amp,
    AmpAmp,
    Bang,
    BangEq,
    Colon,
    Comma,
    Eq,
    EqEq,
    Ge,
    Gt,
    LBrace,
    Le,
    LParen,
    Lt,
    Minus,
    Percent,
    PipePipe,
    Plus,
    RBrace,
    RParen,
    Arrow,
    Semicolon,
    Slash,
    Star,
}

pub fn lex(_source_name: &str, source: &str) -> Result<Vec<Token>, Vec<Diagnostic>> {
    let mut lexer = Lexer {
        source,
        index: 0,
        diagnostics: Vec::new(),
        tokens: Vec::new(),
    };
    lexer.run();
    if lexer.diagnostics.is_empty() {
        Ok(lexer.tokens)
    } else {
        Err(lexer.diagnostics)
    }
}

struct Lexer<'a> {
    source: &'a str,
    index: usize,
    diagnostics: Vec<Diagnostic>,
    tokens: Vec<Token>,
}

impl Lexer<'_> {
    fn run(&mut self) {
        while let Some(ch) = self.peek_char() {
            match ch {
                ' ' | '\t' | '\r' | '\n' => {
                    self.advance_char();
                }
                '/' if self.peek_next_char() == Some('/') => self.skip_line_comment(),
                '0'..='9' => self.lex_number(),
                'a'..='z' | 'A'..='Z' | '_' => self.lex_ident_or_keyword(),
                _ => self.lex_symbol(),
            }
        }
        self.tokens.push(Token {
            kind: TokenKind::Eof,
            span: Span::new(self.index, self.index),
        });
    }

    fn lex_number(&mut self) {
        let start = self.index;
        while matches!(self.peek_char(), Some('0'..='9')) {
            self.advance_char();
        }

        let mut is_float = false;
        if self.peek_char() == Some('.') && matches!(self.peek_next_char(), Some('0'..='9')) {
            is_float = true;
            self.advance_char();
            while matches!(self.peek_char(), Some('0'..='9')) {
                self.advance_char();
            }
        }

        let text = &self.source[start..self.index];
        let span = Span::new(start, self.index);
        let kind = if is_float {
            match text.parse::<f64>() {
                Ok(value) => TokenKind::Float(value),
                Err(_) => {
                    self.diagnostics
                        .push(Diagnostic::new(span, "invalid floating point literal"));
                    return;
                }
            }
        } else {
            match text.parse::<i64>() {
                Ok(value) => TokenKind::Int(value),
                Err(_) => {
                    self.diagnostics
                        .push(Diagnostic::new(span, "invalid integer literal"));
                    return;
                }
            }
        };
        self.tokens.push(Token { kind, span });
    }

    fn lex_ident_or_keyword(&mut self) {
        let start = self.index;
        while matches!(
            self.peek_char(),
            Some('a'..='z' | 'A'..='Z' | '0'..='9' | '_')
        ) {
            self.advance_char();
        }
        let text = &self.source[start..self.index];
        let kind = match text {
            "alias" => TokenKind::Keyword(Keyword::Alias),
            "assume" => TokenKind::Keyword(Keyword::Assume),
            "bool" => TokenKind::Keyword(Keyword::Bool),
            "effects" => TokenKind::Keyword(Keyword::Effects),
            "else" => TokenKind::Keyword(Keyword::Else),
            "f64" => TokenKind::Keyword(Keyword::F64),
            "false" => TokenKind::Keyword(Keyword::False),
            "ffi" => TokenKind::Keyword(Keyword::Ffi),
            "fn" => TokenKind::Keyword(Keyword::Fn),
            "heap" => TokenKind::Keyword(Keyword::Heap),
            "i32" => TokenKind::Keyword(Keyword::I32),
            "i64" => TokenKind::Keyword(Keyword::I64),
            "if" => TokenKind::Keyword(Keyword::If),
            "io" => TokenKind::Keyword(Keyword::Io),
            "let" => TokenKind::Keyword(Keyword::Let),
            "mem" => TokenKind::Keyword(Keyword::Mem),
            "mut" => TokenKind::Keyword(Keyword::Mut),
            "pure" => TokenKind::Keyword(Keyword::Pure),
            "return" => TokenKind::Keyword(Keyword::Return),
            "true" => TokenKind::Keyword(Keyword::True),
            "unsafe" => TokenKind::Keyword(Keyword::Unsafe),
            "void" => TokenKind::Keyword(Keyword::Void),
            "while" => TokenKind::Keyword(Keyword::While),
            _ => TokenKind::Ident(text.to_string()),
        };
        self.tokens.push(Token {
            kind,
            span: Span::new(start, self.index),
        });
    }

    fn lex_symbol(&mut self) {
        let start = self.index;
        let Some(ch) = self.advance_char() else {
            return;
        };

        let kind = match ch {
            '&' if self.consume_if('&') => Some(TokenKind::Symbol(Symbol::AmpAmp)),
            '&' => Some(TokenKind::Symbol(Symbol::Amp)),
            '!' if self.consume_if('=') => Some(TokenKind::Symbol(Symbol::BangEq)),
            '!' => Some(TokenKind::Symbol(Symbol::Bang)),
            ':' => Some(TokenKind::Symbol(Symbol::Colon)),
            ',' => Some(TokenKind::Symbol(Symbol::Comma)),
            '=' if self.consume_if('=') => Some(TokenKind::Symbol(Symbol::EqEq)),
            '=' => Some(TokenKind::Symbol(Symbol::Eq)),
            '>' if self.consume_if('=') => Some(TokenKind::Symbol(Symbol::Ge)),
            '>' => Some(TokenKind::Symbol(Symbol::Gt)),
            '{' => Some(TokenKind::Symbol(Symbol::LBrace)),
            '<' if self.consume_if('=') => Some(TokenKind::Symbol(Symbol::Le)),
            '<' => Some(TokenKind::Symbol(Symbol::Lt)),
            '(' => Some(TokenKind::Symbol(Symbol::LParen)),
            '-' if self.consume_if('>') => Some(TokenKind::Symbol(Symbol::Arrow)),
            '-' => Some(TokenKind::Symbol(Symbol::Minus)),
            '%' => Some(TokenKind::Symbol(Symbol::Percent)),
            '|' if self.consume_if('|') => Some(TokenKind::Symbol(Symbol::PipePipe)),
            '+' => Some(TokenKind::Symbol(Symbol::Plus)),
            '}' => Some(TokenKind::Symbol(Symbol::RBrace)),
            ')' => Some(TokenKind::Symbol(Symbol::RParen)),
            ';' => Some(TokenKind::Symbol(Symbol::Semicolon)),
            '/' => Some(TokenKind::Symbol(Symbol::Slash)),
            '*' => Some(TokenKind::Symbol(Symbol::Star)),
            _ => None,
        };

        if let Some(kind) = kind {
            self.tokens.push(Token {
                kind,
                span: Span::new(start, self.index),
            });
        } else {
            self.diagnostics.push(Diagnostic::new(
                Span::new(start, self.index),
                format!("unexpected character `{ch}`"),
            ));
        }
    }

    fn skip_line_comment(&mut self) {
        while let Some(ch) = self.peek_char() {
            self.advance_char();
            if ch == '\n' {
                break;
            }
        }
    }

    fn consume_if(&mut self, expected: char) -> bool {
        if self.peek_char() == Some(expected) {
            self.advance_char();
            true
        } else {
            false
        }
    }

    fn peek_char(&self) -> Option<char> {
        self.source[self.index..].chars().next()
    }

    fn peek_next_char(&self) -> Option<char> {
        let mut chars = self.source[self.index..].chars();
        chars.next()?;
        chars.next()
    }

    fn advance_char(&mut self) -> Option<char> {
        let ch = self.peek_char()?;
        self.index += ch.len_utf8();
        Some(ch)
    }
}

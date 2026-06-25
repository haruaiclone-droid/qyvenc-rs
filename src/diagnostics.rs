#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }

    pub fn join(self, other: Span) -> Self {
        Self {
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub span: Span,
    pub message: String,
}

impl Diagnostic {
    pub fn new(span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            message: message.into(),
        }
    }
}

pub fn format_diagnostics(source_name: &str, source: &str, diagnostics: &[Diagnostic]) -> String {
    let mut output = String::new();
    for diagnostic in diagnostics {
        let (line, column) = line_column(source, diagnostic.span.start);
        output.push_str(&format!(
            "{source_name}:{line}:{column}: error: {}\n",
            diagnostic.message
        ));

        if let Some(line_text) = source.lines().nth(line.saturating_sub(1)) {
            output.push_str(line_text);
            output.push('\n');
            let caret_column = column.saturating_sub(1);
            output.push_str(&" ".repeat(caret_column));
            let width = diagnostic
                .span
                .end
                .saturating_sub(diagnostic.span.start)
                .max(1);
            output.push_str(&"^".repeat(width.min(80)));
            output.push('\n');
        }
    }
    output
}

fn line_column(source: &str, byte_index: usize) -> (usize, usize) {
    let mut line = 1;
    let mut column = 1;
    for (index, ch) in source.char_indices() {
        if index >= byte_index {
            break;
        }
        if ch == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    (line, column)
}

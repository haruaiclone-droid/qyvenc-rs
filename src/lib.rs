pub mod ast;
pub mod codegen_c;
pub mod codegen_llvm;
pub mod diagnostics;
pub mod lexer;
pub mod mir;
pub mod parser;
pub mod sema;

pub use diagnostics::{Diagnostic, Span, format_diagnostics};

pub fn check(source_name: &str, source: &str) -> Result<(), Vec<Diagnostic>> {
    let program = parse(source_name, source)?;
    sema::check_program(&program)
}

pub fn compile_to_c(source_name: &str, source: &str) -> Result<String, Vec<Diagnostic>> {
    let program = parse(source_name, source)?;
    sema::check_program(&program)?;
    Ok(codegen_c::emit_program(&program))
}

pub fn compile_to_llvm_ir(source_name: &str, source: &str) -> Result<String, Vec<Diagnostic>> {
    let mir = lower_to_mir(source_name, source)?;
    Ok(codegen_llvm::emit_program(&mir))
}

pub fn lower_to_mir(source_name: &str, source: &str) -> Result<mir::MirProgram, Vec<Diagnostic>> {
    let program = parse(source_name, source)?;
    sema::check_program(&program)?;
    Ok(mir::lower_program(&program))
}

pub fn parse(source_name: &str, source: &str) -> Result<ast::Program, Vec<Diagnostic>> {
    let tokens = lexer::lex(source_name, source)?;
    parser::parse(source_name, &tokens)
}

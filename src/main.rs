use std::env;
use std::fs;
use std::process;

use qyvenc::{check, compile_to_c, compile_to_llvm_ir};

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 || args[1] == "--help" || args[1] == "-h" {
        print_help();
        return;
    }

    if args[1] == "--version" || args[1] == "-V" {
        println!("qyvenc {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    let result = match args[1].as_str() {
        "check" => run_check(&args[2..]),
        "emit-c" => run_emit_c(&args[2..]),
        "emit-llvm" => run_emit_llvm(&args[2..]),
        other => Err(format!("unknown command `{other}`")),
    };

    if let Err(message) = result {
        eprintln!("{message}");
        process::exit(1);
    }
}

fn run_check(args: &[String]) -> Result<(), String> {
    if args.len() != 1 {
        return Err("usage: qyvenc check <file.qyv>".to_string());
    }

    let path = &args[0];
    let source = read_source(path)?;
    match check(path, &source) {
        Ok(()) => Ok(()),
        Err(diagnostics) => Err(qyvenc::format_diagnostics(path, &source, &diagnostics)),
    }
}

fn run_emit_c(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("usage: qyvenc emit-c <file.qyv> [-o output.c]".to_string());
    }

    let input = &args[0];
    let mut output = None;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                index += 1;
                if index == args.len() {
                    return Err("missing output path after -o".to_string());
                }
                output = Some(args[index].clone());
            }
            other => return Err(format!("unexpected argument `{other}`")),
        }
        index += 1;
    }

    let source = read_source(input)?;
    let c = match compile_to_c(input, &source) {
        Ok(c) => c,
        Err(diagnostics) => {
            return Err(qyvenc::format_diagnostics(input, &source, &diagnostics));
        }
    };

    if let Some(path) = output {
        fs::write(&path, c).map_err(|err| format!("failed to write `{path}`: {err}"))?;
    } else {
        print!("{c}");
    }

    Ok(())
}

fn run_emit_llvm(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("usage: qyvenc emit-llvm <file.qyv> [-o output.ll]".to_string());
    }

    let input = &args[0];
    let mut output = None;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                index += 1;
                if index == args.len() {
                    return Err("missing output path after -o".to_string());
                }
                output = Some(args[index].clone());
            }
            other => return Err(format!("unexpected argument `{other}`")),
        }
        index += 1;
    }

    let source = read_source(input)?;
    let ir = match compile_to_llvm_ir(input, &source) {
        Ok(ir) => ir,
        Err(diagnostics) => {
            return Err(qyvenc::format_diagnostics(input, &source, &diagnostics));
        }
    };

    if let Some(path) = output {
        fs::write(&path, ir).map_err(|err| format!("failed to write `{path}`: {err}"))?;
    } else {
        print!("{ir}");
    }

    Ok(())
}

fn read_source(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|err| format!("failed to read `{path}`: {err}"))
}

fn print_help() {
    println!(
        "qyvenc - the Qyven compiler\n\n\
         Usage:\n\
           qyvenc check <file.qyv>\n\
           qyvenc emit-c <file.qyv> [-o output.c]\n\n\
           qyvenc emit-llvm <file.qyv> [-o output.ll]\n\n\
         Qyven requires explicit function effects, noalias references by default,\n\
         and explicit heap allocation."
    );
}

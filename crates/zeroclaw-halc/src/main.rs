//! `halc` — HAL DSL compiler entry point.
//!
//! Usage:
//! ```text
//! halc <input.hal> [-o output.rs] [--dump-ast] [--target stm32|rpi]
//! ```

use clap::Parser as ClapParser;
use clap::ValueEnum;
use std::fs;
use std::path::PathBuf;
use zeroclaw_halc::{analyzer, codegen, lexer, parser};
use zeroclaw_halc::codegen::HalTarget;

/// zeroclaw-halc: compiles `.hal` hardware description files to Rust HAL init code.
#[derive(ClapParser)]
#[command(
    name = "halc",
    version = "0.1.0",
    about = "Compiles .hal files to Rust HAL initialisation code"
)]
struct Cli {
    /// Input `.hal` file
    input: PathBuf,

    /// Output `.rs` file (defaults to stdout if omitted)
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Print the AST instead of generating code (useful for debugging)
    #[arg(long)]
    dump_ast: bool,

    /// HAL backend to target
    #[arg(long, value_enum, default_value_t = CliTarget::Stm32)]
    target: CliTarget,
}

/// HAL target selection (mirrors HalTarget for clap).
#[derive(Clone, ValueEnum)]
enum CliTarget {
    /// STM32 via stm32f4xx-hal (default)
    Stm32,
    /// Raspberry Pi via rppal
    Rpi,
}

impl From<CliTarget> for HalTarget {
    fn from(t: CliTarget) -> Self {
        match t {
            CliTarget::Stm32 => HalTarget::Stm32,
            CliTarget::Rpi   => HalTarget::Rpi,
        }
    }
}

fn main() {
    let cli = Cli::parse();
    let hal_target = HalTarget::from(cli.target);

    // ── 1. Read ───────────────────────────────────────────────────────────
    let source = fs::read_to_string(&cli.input).unwrap_or_else(|e| {
        eprintln!("error: cannot read {:?}: {}", cli.input, e);
        std::process::exit(1);
    });

    // ── 2. Lex ────────────────────────────────────────────────────────────
    let tokens = match lexer::Lexer::new(&source).tokenize() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("lex error: {}", e);
            std::process::exit(1);
        }
    };

    // ── 3. Parse ──────────────────────────────────────────────────────────
    let ast = match parser::Parser::new(tokens).parse() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("parse error: {}", e);
            std::process::exit(1);
        }
    };

    if cli.dump_ast {
        println!("{:#?}", ast);
        return;
    }

    // ── 4. Analyze ────────────────────────────────────────────────────────
    if let Err(errors) = analyzer::Analyzer::for_target(hal_target.clone()).analyze(&ast) {
        for e in &errors {
            eprintln!("semantic error: {}", e);
        }
        std::process::exit(1);
    }

    // ── 5. Codegen ────────────────────────────────────────────────────────
    let output = codegen::CodeGen::with_target(hal_target).generate(&ast);

    // ── 6. Write ──────────────────────────────────────────────────────────
    match cli.output {
        Some(ref path) => {
            fs::write(path, &output).unwrap_or_else(|e| {
                eprintln!("error writing {:?}: {}", path, e);
                std::process::exit(1);
            });
            eprintln!("halc: wrote {:?}", path);
        }
        None => print!("{}", output),
    }
}

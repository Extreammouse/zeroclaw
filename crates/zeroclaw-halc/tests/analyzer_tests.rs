//! Integration tests — semantic analyzer.

use zeroclaw_halc::{analyzer::Analyzer, lexer::Lexer, parser::Parser};

fn compile(src: &str) -> Result<(), Vec<zeroclaw_halc::analyzer::AnalysisError>> {
    let tokens = Lexer::new(src).tokenize().expect("lex failed");
    let ast = Parser::new(tokens).parse().expect("parse failed");
    Analyzer::new().analyze(&ast)
}

#[test]
fn valid_zeroclaw_hal_passes_analysis() {
    let src = include_str!("../examples/zeroclaw.hal");
    assert!(compile(src).is_ok(), "expected Ok for valid input");
}

#[test]
fn duplicate_pin_is_rejected() {
    let src = r#"
device test {
  gpio LED    { pin: PA1  direction: output }
  gpio BUTTON { pin: PA1  direction: input  }
}"#;
    let result = compile(src);
    assert!(result.is_err());
    let errs = result.unwrap_err();
    assert!(
        errs.iter().any(|e| {
            matches!(e, zeroclaw_halc::analyzer::AnalysisError::DuplicatePin(..))
        }),
        "expected DuplicatePin error, got: {:?}",
        errs
    );
}

#[test]
fn duplicate_pwm_channel_is_rejected() {
    let src = r#"
device test {
  servo A { pin: PA1  pwm_channel: 1  range: 0..90   frequency_hz: 50 }
  servo B { pin: PA2  pwm_channel: 1  range: 0..180  frequency_hz: 50 }
}"#;
    let result = compile(src);
    assert!(result.is_err());
    let errs = result.unwrap_err();
    assert!(
        errs.iter().any(|e| {
            matches!(e, zeroclaw_halc::analyzer::AnalysisError::DuplicatePwmChannel(..))
        }),
        "expected DuplicatePwmChannel error, got: {:?}",
        errs
    );
}

#[test]
fn inverted_range_is_rejected() {
    let src = r#"
device test {
  servo S { pin: PA1  pwm_channel: 1  range: 180..0  frequency_hz: 50 }
}"#;
    let result = compile(src);
    assert!(result.is_err());
    let errs = result.unwrap_err();
    assert!(
        errs.iter().any(|e| {
            matches!(e, zeroclaw_halc::analyzer::AnalysisError::InvalidRange(..))
        }),
        "expected InvalidRange error, got: {:?}",
        errs
    );
}

#[test]
fn multiple_errors_all_reported() {
    // Two duplicate pins — both should be reported, not short-circuited.
    let src = r#"
device test {
  gpio A { pin: PA1  direction: output }
  gpio B { pin: PA1  direction: input  }
  gpio C { pin: PA2  direction: output }
  gpio D { pin: PA2  direction: input  }
}"#;
    let errs = compile(src).unwrap_err();
    let dup_count = errs
        .iter()
        .filter(|e| matches!(e, zeroclaw_halc::analyzer::AnalysisError::DuplicatePin(..)))
        .count();
    assert_eq!(dup_count, 2, "expected 2 DuplicatePin errors, got: {:?}", errs);
}

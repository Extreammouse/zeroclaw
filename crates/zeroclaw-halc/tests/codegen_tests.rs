//! Integration tests — code generator.

use zeroclaw_halc::{analyzer::Analyzer, codegen::CodeGen, lexer::Lexer, parser::Parser};

/// Run the full pipeline and return generated Rust source.
fn generate(src: &str) -> String {
    let tokens = Lexer::new(src).tokenize().expect("lex failed");
    let ast = Parser::new(tokens).parse().expect("parse failed");
    Analyzer::new().analyze(&ast).expect("analysis failed");
    CodeGen::new().generate(&ast)
}

#[test]
fn full_zeroclaw_hal_generates_code() {
    let src = include_str!("../examples/zeroclaw.hal");
    let code = generate(src);
    assert!(!code.is_empty());
}

#[test]
fn header_comment_present() {
    let code = generate(include_str!("../examples/zeroclaw.hal"));
    assert!(code.contains("AUTO-GENERATED"), "missing header");
}

#[test]
fn struct_name_derived_from_device_name() {
    let code = generate(include_str!("../examples/zeroclaw.hal"));
    assert!(code.contains("pub struct ZeroclawHal"), "wrong struct name: \n{code}");
}

#[test]
fn init_fn_present() {
    let code = generate(include_str!("../examples/zeroclaw.hal"));
    assert!(code.contains("pub fn init_hal("), "missing init_hal fn");
}

#[test]
fn gpio_output_has_correct_type() {
    let src = r#"
device myboard {
  gpio LED { pin: PC13  direction: output  active_low: true }
}"#;
    let code = generate(src);
    assert!(
        code.contains("gpio::Pin<'C', 13, gpio::Output>"),
        "wrong type: {code}"
    );
}

#[test]
fn gpio_input_has_correct_type() {
    let src = r#"
device myboard {
  gpio BUTTON { pin: PA0  direction: input  pull: up }
}"#;
    let code = generate(src);
    assert!(
        code.contains("gpio::Pin<'A', 0, gpio::Input>"),
        "wrong type: {code}"
    );
}

#[test]
fn gpio_output_uses_push_pull_init() {
    let src = r#"
device myboard {
  gpio LED { pin: PC13  direction: output }
}"#;
    let code = generate(src);
    assert!(code.contains("into_push_pull_output()"), "missing push-pull init");
}

#[test]
fn gpio_input_pull_up_init() {
    let src = r#"
device myboard {
  gpio BTN { pin: PA0  direction: input  pull: up }
}"#;
    let code = generate(src);
    assert!(code.contains("into_pull_up_input()"), "missing pull-up init");
}

#[test]
fn gpio_input_pull_down_init() {
    let src = r#"
device myboard {
  gpio BTN { pin: PA0  direction: input  pull: down }
}"#;
    let code = generate(src);
    assert!(code.contains("into_pull_down_input()"), "missing pull-down init");
}

#[test]
fn motor_field_has_motor_driver_type() {
    let src = r#"
device myboard {
  motor DRIVE { pwm_pin: PB0  dir_pin: PB1  pwm_channel: 1 }
}"#;
    let code = generate(src);
    assert!(code.contains("MotorDriver"), "missing MotorDriver type");
}

#[test]
fn servo_field_has_pwm_channel_type() {
    let src = r#"
device myboard {
  servo CLAW { pin: PA1  pwm_channel: 1  range: 0..180  frequency_hz: 50 }
}"#;
    let code = generate(src);
    assert!(code.contains("PwmChannel"), "missing PwmChannel type");
}

#[test]
fn gpio_splits_emitted_for_used_ports() {
    let src = r#"
device myboard {
  gpio LED    { pin: PC13  direction: output }
  gpio BUTTON { pin: PA0   direction: input  }
}"#;
    let code = generate(src);
    assert!(code.contains("dp.GPIOC.split()"), "missing GPIOC split");
    assert!(code.contains("dp.GPIOA.split()"), "missing GPIOA split");
}

#[test]
fn return_struct_contains_all_fields() {
    let src = r#"
device myboard {
  gpio LED    { pin: PC13  direction: output }
  gpio BUTTON { pin: PA0   direction: input  }
}"#;
    let code = generate(src);
    // Return struct must contain field names (snake_cased)
    assert!(code.contains("led,"), "missing led field in return struct");
    assert!(code.contains("button,"), "missing button field in return struct");
}

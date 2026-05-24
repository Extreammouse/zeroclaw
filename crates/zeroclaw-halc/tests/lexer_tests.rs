//! Integration tests — lexer.

use zeroclaw_halc::lexer::{Lexer, TokenKind};

fn lex(src: &str) -> Vec<TokenKind> {
    Lexer::new(src)
        .tokenize()
        .expect("tokenize failed")
        .into_iter()
        .map(|t| t.kind)
        .collect()
}

#[test]
fn pin_literal_pa1() {
    assert_eq!(lex("PA1")[0], TokenKind::PinLit('A', 1));
}

#[test]
fn pin_literal_pb13() {
    assert_eq!(lex("PB13")[0], TokenKind::PinLit('B', 13));
}

#[test]
fn hex_address_0x68() {
    assert_eq!(lex("0x68")[0], TokenKind::Number(0x68));
}

#[test]
fn keywords_device_servo_motor_sensor_gpio() {
    let toks = lex("device servo motor sensor gpio");
    assert_eq!(toks[0], TokenKind::Device);
    assert_eq!(toks[1], TokenKind::Servo);
    assert_eq!(toks[2], TokenKind::Motor);
    assert_eq!(toks[3], TokenKind::Sensor);
    assert_eq!(toks[4], TokenKind::Gpio);
}

#[test]
fn bool_literals() {
    let toks = lex("true false");
    assert_eq!(toks[0], TokenKind::Bool(true));
    assert_eq!(toks[1], TokenKind::Bool(false));
}

#[test]
fn dotdot_range() {
    let toks = lex("0..180");
    assert_eq!(toks[0], TokenKind::Number(0));
    assert_eq!(toks[1], TokenKind::DotDot);
    assert_eq!(toks[2], TokenKind::Number(180));
}

#[test]
fn comment_is_ignored() {
    let toks = lex("# full line comment\ndevice");
    assert_eq!(toks[0], TokenKind::Device);
}

#[test]
fn eof_always_present() {
    let toks = lex("device");
    assert_eq!(toks.last().unwrap(), &TokenKind::EOF);
}

#[test]
fn protocol_enum_values() {
    let toks = lex("I2C SPI UART");
    assert_eq!(toks[0], TokenKind::I2C);
    assert_eq!(toks[1], TokenKind::SPI);
    assert_eq!(toks[2], TokenKind::UART);
}

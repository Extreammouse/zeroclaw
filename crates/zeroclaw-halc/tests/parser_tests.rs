//! Integration tests — parser.

use zeroclaw_halc::{
    ast::Peripheral,
    lexer::Lexer,
    parser::Parser,
};

fn parse(src: &str) -> zeroclaw_halc::ast::Program {
    let tokens = Lexer::new(src).tokenize().expect("lex failed");
    Parser::new(tokens).parse().expect("parse failed")
}

#[test]
fn parses_full_zeroclaw_hal() {
    let src = include_str!("../examples/zeroclaw.hal");
    let program = parse(src);
    assert_eq!(program.device.name, "zeroclaw");
    assert_eq!(program.device.peripherals.len(), 7);
}

#[test]
fn parses_simple_hal() {
    let src = include_str!("../examples/simple.hal");
    let program = parse(src);
    assert_eq!(program.device.name, "simple");
    assert_eq!(program.device.peripherals.len(), 2);
}

#[test]
fn servo_fields_correct() {
    let src = r#"
device test {
  servo CLAW_LEFT {
    pin: PA1
    pwm_channel: 1
    range: 0..180
    frequency_hz: 50
  }
}"#;
    let program = parse(src);
    if let Peripheral::Servo(s) = &program.device.peripherals[0] {
        assert_eq!(s.name, "CLAW_LEFT");
        assert_eq!(s.pin.port, 'A');
        assert_eq!(s.pin.number, 1);
        assert_eq!(s.pwm_channel, 1);
        assert_eq!(s.range, (0, 180));
        assert_eq!(s.frequency_hz, 50);
    } else {
        panic!("expected Servo");
    }
}

#[test]
fn motor_fields_correct() {
    let src = r#"
device test {
  motor DRIVE_LEFT {
    pwm_pin: PB0
    dir_pin: PB1
    pwm_channel: 3
  }
}"#;
    let program = parse(src);
    if let Peripheral::Motor(m) = &program.device.peripherals[0] {
        assert_eq!(m.name, "DRIVE_LEFT");
        assert_eq!(m.pwm_pin.port, 'B');
        assert_eq!(m.pwm_pin.number, 0);
        assert_eq!(m.dir_pin.port, 'B');
        assert_eq!(m.dir_pin.number, 1);
        assert_eq!(m.pwm_channel, 3);
    } else {
        panic!("expected Motor");
    }
}

#[test]
fn sensor_fields_correct() {
    let src = r#"
device test {
  sensor IMU {
    protocol: I2C
    sda: PB7
    scl: PB6
    address: 0x68
  }
}"#;
    let program = parse(src);
    if let Peripheral::Sensor(s) = &program.device.peripherals[0] {
        assert_eq!(s.name, "IMU");
        assert_eq!(s.address, Some(0x68));
        assert_eq!(s.pins.len(), 2);
    } else {
        panic!("expected Sensor");
    }
}

#[test]
fn gpio_output_fields_correct() {
    let src = r#"
device test {
  gpio LED {
    pin: PC13
    direction: output
    active_low: true
  }
}"#;
    let program = parse(src);
    if let Peripheral::Gpio(g) = &program.device.peripherals[0] {
        assert_eq!(g.name, "LED");
        assert_eq!(g.pin.port, 'C');
        assert_eq!(g.pin.number, 13);
        assert!(g.active_low);
    } else {
        panic!("expected Gpio");
    }
}

#[test]
fn gpio_input_with_pull_up() {
    let src = r#"
device test {
  gpio BUTTON {
    pin: PA0
    direction: input
    pull: up
  }
}"#;
    let program = parse(src);
    if let Peripheral::Gpio(g) = &program.device.peripherals[0] {
        assert_eq!(g.name, "BUTTON");
        assert!(matches!(g.pull, Some(zeroclaw_halc::ast::Pull::Up)));
    } else {
        panic!("expected Gpio");
    }
}

#[test]
fn missing_required_field_returns_error() {
    let src = r#"
device test {
  servo BAD {
    pwm_channel: 1
    range: 0..180
  }
}"#;
    let tokens = Lexer::new(src).tokenize().expect("lex failed");
    let err = Parser::new(tokens).parse();
    assert!(err.is_err(), "expected parse error for missing pin field");
}

//! AST node types for the HAL DSL.
//!
//! Every grammar construct maps to a typed node here. The parser produces
//! a [`Program`]; the analyzer validates it; the codegen walks it.

/// Top-level parsed file.
#[derive(Debug, Clone)]
pub struct Program {
    pub device: Device,
}

#[derive(Debug, Clone)]
pub struct Device {
    pub name: String,
    pub peripherals: Vec<Peripheral>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum Peripheral {
    Servo(ServoDecl),
    Motor(MotorDecl),
    Sensor(SensorDecl),
    Gpio(GpioDecl),
}

#[derive(Debug, Clone)]
pub struct ServoDecl {
    pub name: String,
    pub pin: Pin,
    pub pwm_channel: u8,
    /// (min_degrees, max_degrees)
    pub range: (u16, u16),
    pub frequency_hz: u32,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct MotorDecl {
    pub name: String,
    pub pwm_pin: Pin,
    pub dir_pin: Pin,
    pub pwm_channel: u8,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct SensorDecl {
    pub name: String,
    pub protocol: Protocol,
    /// Named pins: ("sda", PB7), ("scl", PB6), etc.
    pub pins: Vec<(String, Pin)>,
    pub address: Option<u8>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct GpioDecl {
    pub name: String,
    pub pin: Pin,
    pub direction: Direction,
    pub pull: Option<Pull>,
    pub active_low: bool,
    pub span: Span,
}

/// A GPIO pin like `PA1`, `PB7`, `PC13`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    /// Port letter: 'A', 'B', 'C', …
    pub port: char,
    /// Pin number 0–15.
    pub number: u8,
}

impl std::fmt::Display for Pin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "P{}{}", self.port, self.number)
    }
}

#[derive(Debug, Clone)]
pub enum Protocol {
    I2C,
    SPI,
    UART,
}

#[derive(Debug, Clone)]
pub enum Direction {
    Input,
    Output,
}

#[derive(Debug, Clone)]
pub enum Pull {
    Up,
    Down,
    None,
}

/// Source location for error messages.
#[derive(Debug, Clone, Default)]
pub struct Span {
    pub line: usize,
    pub col: usize,
}

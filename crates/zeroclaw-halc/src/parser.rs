//! Recursive-descent parser — converts a token stream into a typed AST.
//!
//! Each grammar production maps to a method:
//!
//! ```text
//! program    := "device" IDENT "{" peripheral* "}" EOF
//! peripheral := servo | motor | sensor | gpio
//! servo      := "servo" IDENT "{" servo_field* "}"
//! motor      := "motor" IDENT "{" motor_field* "}"
//! sensor     := "sensor" IDENT "{" sensor_field* "}"
//! gpio       := "gpio" IDENT "{" gpio_field* "}"
//! range      := NUMBER ".." NUMBER
//! ```

use crate::ast::{
    Device, Direction, GpioDecl, MotorDecl, Peripheral, Pin, Program, Protocol, Pull, SensorDecl,
    ServoDecl, Span,
};
use crate::lexer::{Token, TokenKind};

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    /// Entry point — parse a full `.hal` file.
    pub fn parse(&mut self) -> Result<Program, ParseError> {
        let device = self.parse_device()?;
        self.expect(TokenKind::EOF)?;
        Ok(Program { device })
    }

    // ── top-level ─────────────────────────────────────────────────────────

    fn parse_device(&mut self) -> Result<Device, ParseError> {
        self.expect(TokenKind::Device)?;
        let name = self.expect_ident()?;
        let span = self.current_span();
        self.expect(TokenKind::LBrace)?;

        let mut peripherals = Vec::new();
        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::EOF) {
            peripherals.push(self.parse_peripheral()?);
        }
        self.expect(TokenKind::RBrace)?;
        Ok(Device { name, peripherals, span })
    }

    fn parse_peripheral(&mut self) -> Result<Peripheral, ParseError> {
        match self.current().kind.clone() {
            TokenKind::Servo => Ok(Peripheral::Servo(self.parse_servo()?)),
            TokenKind::Motor => Ok(Peripheral::Motor(self.parse_motor()?)),
            TokenKind::Sensor => Ok(Peripheral::Sensor(self.parse_sensor()?)),
            TokenKind::Gpio => Ok(Peripheral::Gpio(self.parse_gpio()?)),
            ref other => Err(ParseError::UnexpectedToken(
                format!("{other:?}"),
                self.current().line,
            )),
        }
    }

    // ── peripherals ───────────────────────────────────────────────────────

    fn parse_servo(&mut self) -> Result<ServoDecl, ParseError> {
        self.advance(); // consume 'servo'
        let name = self.expect_ident()?;
        let span = self.current_span();
        self.expect(TokenKind::LBrace)?;

        let mut pin = None;
        let mut pwm_channel = None;
        let mut range = None;
        let mut frequency_hz = 50u32;

        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::EOF) {
            match self.current().kind.clone() {
                TokenKind::Pin => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    pin = Some(self.expect_pin()?);
                }
                TokenKind::PwmChannel => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    pwm_channel = Some(self.expect_number()? as u8);
                }
                TokenKind::Range => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    range = Some(self.parse_range()?);
                }
                TokenKind::FrequencyHz => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    frequency_hz = self.expect_number()? as u32;
                }
                ref other => {
                    return Err(ParseError::UnexpectedToken(
                        format!("{other:?}"),
                        self.current().line,
                    ));
                }
            }
        }
        self.expect(TokenKind::RBrace)?;

        Ok(ServoDecl {
            name,
            pin: pin.ok_or(ParseError::MissingField("pin"))?,
            pwm_channel: pwm_channel.ok_or(ParseError::MissingField("pwm_channel"))?,
            range: range.ok_or(ParseError::MissingField("range"))?,
            frequency_hz,
            span,
        })
    }

    fn parse_motor(&mut self) -> Result<MotorDecl, ParseError> {
        self.advance(); // consume 'motor'
        let name = self.expect_ident()?;
        let span = self.current_span();
        self.expect(TokenKind::LBrace)?;

        let mut pwm_pin = None;
        let mut dir_pin = None;
        let mut pwm_channel = None;

        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::EOF) {
            match self.current().kind.clone() {
                TokenKind::PwmPin => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    pwm_pin = Some(self.expect_pin()?);
                }
                TokenKind::DirPin => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    dir_pin = Some(self.expect_pin()?);
                }
                TokenKind::PwmChannel => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    pwm_channel = Some(self.expect_number()? as u8);
                }
                ref other => {
                    return Err(ParseError::UnexpectedToken(
                        format!("{other:?}"),
                        self.current().line,
                    ));
                }
            }
        }
        self.expect(TokenKind::RBrace)?;

        Ok(MotorDecl {
            name,
            pwm_pin: pwm_pin.ok_or(ParseError::MissingField("pwm_pin"))?,
            dir_pin: dir_pin.ok_or(ParseError::MissingField("dir_pin"))?,
            pwm_channel: pwm_channel.ok_or(ParseError::MissingField("pwm_channel"))?,
            span,
        })
    }

    fn parse_sensor(&mut self) -> Result<SensorDecl, ParseError> {
        self.advance(); // consume 'sensor'
        let name = self.expect_ident()?;
        let span = self.current_span();
        self.expect(TokenKind::LBrace)?;

        let mut protocol = None;
        let mut pins: Vec<(String, Pin)> = Vec::new();
        let mut address = None;

        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::EOF) {
            match self.current().kind.clone() {
                TokenKind::Protocol => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    protocol = Some(self.expect_protocol()?);
                }
                TokenKind::Sda => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    pins.push(("sda".to_string(), self.expect_pin()?));
                }
                TokenKind::Scl => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    pins.push(("scl".to_string(), self.expect_pin()?));
                }
                TokenKind::Address => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    address = Some(self.expect_number()? as u8);
                }
                ref other => {
                    return Err(ParseError::UnexpectedToken(
                        format!("{other:?}"),
                        self.current().line,
                    ));
                }
            }
        }
        self.expect(TokenKind::RBrace)?;

        Ok(SensorDecl {
            name,
            protocol: protocol.ok_or(ParseError::MissingField("protocol"))?,
            pins,
            address,
            span,
        })
    }

    fn parse_gpio(&mut self) -> Result<GpioDecl, ParseError> {
        self.advance(); // consume 'gpio'
        let name = self.expect_ident()?;
        let span = self.current_span();
        self.expect(TokenKind::LBrace)?;

        let mut pin = None;
        let mut direction = None;
        let mut pull = None;
        let mut active_low = false;

        while !self.check(&TokenKind::RBrace) && !self.check(&TokenKind::EOF) {
            match self.current().kind.clone() {
                TokenKind::Pin => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    pin = Some(self.expect_pin()?);
                }
                TokenKind::Direction => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    direction = Some(self.expect_direction()?);
                }
                TokenKind::Pull => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    pull = Some(self.expect_pull()?);
                }
                TokenKind::ActiveLow => {
                    self.advance();
                    self.expect(TokenKind::Colon)?;
                    active_low = self.expect_bool()?;
                }
                ref other => {
                    return Err(ParseError::UnexpectedToken(
                        format!("{other:?}"),
                        self.current().line,
                    ));
                }
            }
        }
        self.expect(TokenKind::RBrace)?;

        Ok(GpioDecl {
            name,
            pin: pin.ok_or(ParseError::MissingField("pin"))?,
            direction: direction.ok_or(ParseError::MissingField("direction"))?,
            pull,
            active_low,
            span,
        })
    }

    fn parse_range(&mut self) -> Result<(u16, u16), ParseError> {
        let start = self.expect_number()? as u16;
        self.expect(TokenKind::DotDot)?;
        let end = self.expect_number()? as u16;
        Ok((start, end))
    }

    // ── terminal helpers ──────────────────────────────────────────────────

    fn current(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn current_span(&self) -> Span {
        Span {
            line: self.current().line,
            col: self.current().col,
        }
    }

    fn advance(&mut self) {
        if self.pos + 1 < self.tokens.len() {
            self.pos += 1;
        }
    }

    fn check(&self, kind: &TokenKind) -> bool {
        &self.current().kind == kind
    }

    fn expect(&mut self, kind: TokenKind) -> Result<(), ParseError> {
        if self.current().kind == kind {
            self.advance();
            Ok(())
        } else {
            Err(ParseError::Expected(
                format!("{kind:?}"),
                format!("{:?}", self.current().kind),
                self.current().line,
            ))
        }
    }

    fn expect_ident(&mut self) -> Result<String, ParseError> {
        if let TokenKind::Ident(s) = self.current().kind.clone() {
            self.advance();
            Ok(s)
        } else {
            Err(ParseError::Expected(
                "identifier".to_string(),
                format!("{:?}", self.current().kind),
                self.current().line,
            ))
        }
    }

    fn expect_pin(&mut self) -> Result<Pin, ParseError> {
        if let TokenKind::PinLit(port, number) = self.current().kind.clone() {
            self.advance();
            Ok(Pin { port, number })
        } else {
            Err(ParseError::Expected(
                "pin literal (e.g. PA1)".to_string(),
                format!("{:?}", self.current().kind),
                self.current().line,
            ))
        }
    }

    fn expect_number(&mut self) -> Result<u64, ParseError> {
        if let TokenKind::Number(n) = self.current().kind.clone() {
            self.advance();
            Ok(n)
        } else {
            Err(ParseError::Expected(
                "number".to_string(),
                format!("{:?}", self.current().kind),
                self.current().line,
            ))
        }
    }

    fn expect_bool(&mut self) -> Result<bool, ParseError> {
        if let TokenKind::Bool(b) = self.current().kind.clone() {
            self.advance();
            Ok(b)
        } else {
            Err(ParseError::Expected(
                "bool (true|false)".to_string(),
                format!("{:?}", self.current().kind),
                self.current().line,
            ))
        }
    }

    fn expect_protocol(&mut self) -> Result<Protocol, ParseError> {
        match self.current().kind.clone() {
            TokenKind::I2C => {
                self.advance();
                Ok(Protocol::I2C)
            }
            TokenKind::SPI => {
                self.advance();
                Ok(Protocol::SPI)
            }
            TokenKind::UART => {
                self.advance();
                Ok(Protocol::UART)
            }
            ref other => Err(ParseError::Expected(
                "protocol (I2C|SPI|UART)".to_string(),
                format!("{other:?}"),
                self.current().line,
            )),
        }
    }

    fn expect_direction(&mut self) -> Result<Direction, ParseError> {
        match self.current().kind.clone() {
            TokenKind::Input => {
                self.advance();
                Ok(Direction::Input)
            }
            TokenKind::Output => {
                self.advance();
                Ok(Direction::Output)
            }
            ref other => Err(ParseError::Expected(
                "direction (input|output)".to_string(),
                format!("{other:?}"),
                self.current().line,
            )),
        }
    }

    fn expect_pull(&mut self) -> Result<Pull, ParseError> {
        match self.current().kind.clone() {
            TokenKind::Up => {
                self.advance();
                Ok(Pull::Up)
            }
            TokenKind::Down => {
                self.advance();
                Ok(Pull::Down)
            }
            ref other => Err(ParseError::Expected(
                "pull (up|down)".to_string(),
                format!("{other:?}"),
                self.current().line,
            )),
        }
    }
}

/// Errors produced by the parser.
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("expected {0}, got {1} at line {2}")]
    Expected(String, String, usize),
    #[error("unexpected token {0} at line {1}")]
    UnexpectedToken(String, usize),
    #[error("missing required field: {0}")]
    MissingField(&'static str),
}

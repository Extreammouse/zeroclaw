//! Semantic analyzer — validates the AST after parsing.
//!
//! Catches errors the parser cannot detect:
//! - Duplicate pin assignments across peripherals
//! - Duplicate PWM channel assignments
//! - Invalid pin numbers (must be 0–15)
//! - Invalid servo range (start must be < end)

use crate::ast::{GpioDecl, MotorDecl, Peripheral, Pin, Program, SensorDecl, ServoDecl};
use crate::codegen::HalTarget;
use std::collections::HashMap;

pub struct Analyzer {
    /// Tracks "PA1" → "CLAW_LEFT" for duplicate-pin detection.
    used_pins: HashMap<String, String>,
    /// Tracks PWM channel number → peripheral name.
    used_pwm_channels: HashMap<u8, String>,
    errors: Vec<AnalysisError>,
    target: HalTarget,
}

impl Analyzer {
    /// Create an analyzer for STM32 (default).
    pub fn new() -> Self {
        Analyzer {
            used_pins: HashMap::new(),
            used_pwm_channels: HashMap::new(),
            errors: Vec::new(),
            target: HalTarget::Stm32,
        }
    }

    /// Create an analyzer for a specific HAL target.
    pub fn for_target(target: HalTarget) -> Self {
        Analyzer {
            used_pins: HashMap::new(),
            used_pwm_channels: HashMap::new(),
            errors: Vec::new(),
            target,
        }
    }

    /// Run all semantic checks on `program`.
    ///
    /// Returns `Ok(())` when no errors were found, or `Err(errors)` with every
    /// error collected (analysis is not short-circuited, so all errors are
    /// reported at once).
    pub fn analyze(&mut self, program: &Program) -> Result<(), Vec<AnalysisError>> {
        for peripheral in &program.device.peripherals {
            match peripheral {
                Peripheral::Servo(s) => self.check_servo(s),
                Peripheral::Motor(m) => self.check_motor(m),
                Peripheral::Sensor(s) => self.check_sensor(s),
                Peripheral::Gpio(g) => self.check_gpio(g),
            }
        }

        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(self.errors.clone())
        }
    }

    // ── per-peripheral checks ─────────────────────────────────────────────

    fn check_servo(&mut self, s: &ServoDecl) {
        self.check_pin(&s.pin, &s.name);
        self.check_pwm_channel(s.pwm_channel, &s.name);
        if s.range.0 >= s.range.1 {
            self.errors.push(AnalysisError::InvalidRange(
                s.name.clone(),
                s.range.0,
                s.range.1,
            ));
        }
    }

    fn check_motor(&mut self, m: &MotorDecl) {
        self.check_pin(&m.pwm_pin, &m.name);
        self.check_pin(&m.dir_pin, &m.name);
        self.check_pwm_channel(m.pwm_channel, &m.name);
    }

    fn check_sensor(&mut self, s: &SensorDecl) {
        for (_, pin) in &s.pins {
            self.check_pin(pin, &s.name);
        }
        // I2C addresses are 7-bit (0x00–0x7F).
        if let Some(addr) = s.address {
            if addr > 0x7F {
                self.errors
                    .push(AnalysisError::InvalidI2cAddress(s.name.clone(), addr));
            }
        }
    }

    fn check_gpio(&mut self, g: &GpioDecl) {
        self.check_pin(&g.pin, &g.name);
    }

    // ── primitive checks ──────────────────────────────────────────────────

    fn check_pin(&mut self, pin: &Pin, owner: &str) {
        // For STM32: port letters A-G, pin number 0-15.
        // For RPi: port letter 'G' (GPIO), number 0-27 (BCM numbering).
        let max_pin = match self.target {
            HalTarget::Rpi  => 40,  // BCM GPIO 0-40 (Pi 4 has up to GPIO40)
            HalTarget::Stm32 => 15, // STM32 ports have pins 0-15
        };
        if pin.number > max_pin {
            self.errors
                .push(AnalysisError::InvalidPin(pin.to_string()));
        }
        let key = pin.to_string();
        if let Some(prev) = self.used_pins.get(&key) {
            self.errors.push(AnalysisError::DuplicatePin(
                key,
                prev.clone(),
                owner.to_string(),
            ));
        } else {
            self.used_pins.insert(key, owner.to_string());
        }
    }

    fn check_pwm_channel(&mut self, ch: u8, owner: &str) {
        if let Some(prev) = self.used_pwm_channels.get(&ch) {
            self.errors.push(AnalysisError::DuplicatePwmChannel(
                ch,
                prev.clone(),
                owner.to_string(),
            ));
        } else {
            self.used_pwm_channels.insert(ch, owner.to_string());
        }
    }
}

impl Default for Analyzer {
    fn default() -> Self {
        Self::new()
    }
}

/// Errors emitted by the semantic analysis pass.
#[derive(Debug, Clone, thiserror::Error)]
pub enum AnalysisError {
    #[error("pin {0} is already used by '{1}' (conflict with '{2}')")]
    DuplicatePin(String, String, String),
    #[error("PWM channel {0} is already used by '{1}' (conflict with '{2}')")]
    DuplicatePwmChannel(u8, String, String),
    #[error("invalid pin {0}: pin number must be 0–15")]
    InvalidPin(String),
    #[error("invalid range in '{0}': {1}..{2} (start must be less than end)")]
    InvalidRange(String, u16, u16),
    #[error("invalid I2C address in '{0}': 0x{1:02X} (must be 0x00–0x7F)")]
    InvalidI2cAddress(String, u8),
}

/// Convenience: run the full analysis and return a flat set of used pin strings.
/// Exposed for use in integration tests.
pub fn used_pins(program: &Program) -> std::collections::HashSet<String> {
    let mut a = Analyzer::new();
    let _ = a.analyze(program);
    a.used_pins.keys().cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::{Device, Direction, GpioDecl, Peripheral, Pin, Program, Span};

    fn gpio(name: &str, port: char, number: u8, dir: Direction) -> Peripheral {
        Peripheral::Gpio(GpioDecl {
            name: name.to_string(),
            pin: Pin { port, number },
            direction: dir,
            pull: None,
            active_low: false,
            span: Span::default(),
        })
    }

    fn program(peripherals: Vec<Peripheral>) -> Program {
        Program {
            device: Device {
                name: "test".to_string(),
                peripherals,
                span: Span::default(),
            },
        }
    }

    #[test]
    fn valid_single_gpio_passes() {
        let p = program(vec![gpio("LED", 'C', 13, Direction::Output)]);
        assert!(Analyzer::new().analyze(&p).is_ok());
    }

    #[test]
    fn duplicate_pin_is_detected() {
        let p = program(vec![
            gpio("LED", 'A', 1, Direction::Output),
            gpio("BUTTON", 'A', 1, Direction::Input),
        ]);
        let errs = Analyzer::new().analyze(&p).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| matches!(e, AnalysisError::DuplicatePin(..))));
    }

    #[test]
    fn invalid_pin_number_is_detected() {
        let p = program(vec![gpio("X", 'A', 16, Direction::Output)]);
        let errs = Analyzer::new().analyze(&p).unwrap_err();
        assert!(errs
            .iter()
            .any(|e| matches!(e, AnalysisError::InvalidPin(..))));
    }
}

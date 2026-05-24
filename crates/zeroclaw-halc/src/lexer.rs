//! Lexer — converts raw `.hal` source text into a flat token stream.
//!
//! Handles:
//! - Keywords (`device`, `servo`, `motor`, `sensor`, `gpio`)
//! - Field keywords (`pin`, `pwm_channel`, `range`, …)
//! - Pin literals (`PA1`, `PB7`, `PC13`)
//! - Hex numbers (`0x68`) and decimal numbers (`50`, `180`)
//! - Boolean literals (`true`, `false`)
//! - Protocol/enum values (`I2C`, `SPI`, `UART`, `input`, `output`, `up`, `down`)
//! - Punctuation (`{`, `}`, `:`, `..`)
//! - Line comments (`# …`)

/// All token variants the lexer can produce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    // ── top-level keywords ────────────────────────────────────────────────
    Device,
    Servo,
    Motor,
    Sensor,
    Gpio,
    // ── field keywords ────────────────────────────────────────────────────
    Pin,
    PwmChannel,
    Range,
    FrequencyHz,
    PwmPin,
    DirPin,
    Protocol,
    Sda,
    Scl,
    Address,
    Direction,
    Pull,
    ActiveLow,
    // ── value tokens ──────────────────────────────────────────────────────
    /// Generic identifier, e.g. `CLAW_LEFT`, `zeroclaw`
    Ident(String),
    /// Pin literal, e.g. `PA1` → `('A', 1)`
    PinLit(char, u8),
    /// Integer literal (decimal or hex)
    Number(u64),
    /// Boolean literal `true` / `false`
    Bool(bool),
    // ── protocol / direction / pull enum values ───────────────────────────
    I2C,
    SPI,
    UART,
    Input,
    Output,
    Up,
    Down,
    // ── punctuation ───────────────────────────────────────────────────────
    LBrace,
    RBrace,
    Colon,
    DotDot,
    // ── sentinel ──────────────────────────────────────────────────────────
    EOF,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
    pub col: usize,
}

/// Hand-written lexer (character-by-character finite automaton).
pub struct Lexer {
    input: Vec<char>,
    pos: usize,
    line: usize,
    col: usize,
}

impl Lexer {
    pub fn new(input: &str) -> Self {
        Lexer {
            input: input.chars().collect(),
            pos: 0,
            line: 1,
            col: 1,
        }
    }

    /// Tokenise the entire source, returning the token stream on success.
    pub fn tokenize(&mut self) -> Result<Vec<Token>, LexError> {
        let mut tokens = Vec::new();
        loop {
            self.skip_whitespace_and_comments();
            if self.pos >= self.input.len() {
                tokens.push(Token {
                    kind: TokenKind::EOF,
                    line: self.line,
                    col: self.col,
                });
                break;
            }
            let tok = self.next_token()?;
            // Discard newlines — they are insignificant in the DSL.
            if tok.kind != TokenKind::EOF {
                tokens.push(tok);
            }
        }
        Ok(tokens)
    }

    // ── private ───────────────────────────────────────────────────────────

    fn next_token(&mut self) -> Result<Token, LexError> {
        let line = self.line;
        let col = self.col;
        let ch = self.current();

        match ch {
            '{' => {
                self.advance();
                Ok(Token { kind: TokenKind::LBrace, line, col })
            }
            '}' => {
                self.advance();
                Ok(Token { kind: TokenKind::RBrace, line, col })
            }
            ':' => {
                self.advance();
                Ok(Token { kind: TokenKind::Colon, line, col })
            }
            '.' if self.peek() == Some('.') => {
                self.advance();
                self.advance();
                Ok(Token { kind: TokenKind::DotDot, line, col })
            }
            '0' if self.peek() == Some('x') || self.peek() == Some('X') => {
                let n = self.read_hex()?;
                Ok(Token { kind: TokenKind::Number(n), line, col })
            }
            c if c.is_ascii_digit() => {
                let n = self.read_decimal();
                Ok(Token { kind: TokenKind::Number(n), line, col })
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let word = self.read_word();
                let kind = self.classify_word(&word);
                Ok(Token { kind, line, col })
            }
            '\n' => {
                self.advance_line();
                // Return a no-op token; the caller discards newlines.
                Ok(Token { kind: TokenKind::EOF, line, col })
            }
            c => Err(LexError::UnexpectedChar(c, line, col)),
        }
    }

    fn classify_word(&self, word: &str) -> TokenKind {
        // Pin literal: starts with 'P', second char uppercase letter, rest are digits.
        // e.g. PA1, PB13, PC0
        // Pin literal: starts with 'P', second char uppercase letter, rest are digits 0-255.
        // Supports STM32-style (PA1, PB13) and RPi-style (PG17, PG27) where 'G' = GPIO.
        if word.len() >= 3 && word.starts_with('P') {
            let mut chars = word.chars().skip(1);
            if let Some(port) = chars.next() {
                if port.is_ascii_uppercase() {
                    let rest: String = chars.collect();
                    if let Ok(num) = rest.parse::<u8>() {
                        return TokenKind::PinLit(port, num);
                    }
                }
            }
        }

        match word {
            "device" => TokenKind::Device,
            "servo" => TokenKind::Servo,
            "motor" => TokenKind::Motor,
            "sensor" => TokenKind::Sensor,
            "gpio" => TokenKind::Gpio,
            "pin" => TokenKind::Pin,
            "pwm_channel" => TokenKind::PwmChannel,
            "range" => TokenKind::Range,
            "frequency_hz" => TokenKind::FrequencyHz,
            "pwm_pin" => TokenKind::PwmPin,
            "dir_pin" => TokenKind::DirPin,
            "protocol" => TokenKind::Protocol,
            "sda" => TokenKind::Sda,
            "scl" => TokenKind::Scl,
            "address" => TokenKind::Address,
            "direction" => TokenKind::Direction,
            "pull" => TokenKind::Pull,
            "active_low" => TokenKind::ActiveLow,
            "I2C" => TokenKind::I2C,
            "SPI" => TokenKind::SPI,
            "UART" => TokenKind::UART,
            "input" => TokenKind::Input,
            "output" => TokenKind::Output,
            "up" => TokenKind::Up,
            "down" => TokenKind::Down,
            "true" => TokenKind::Bool(true),
            "false" => TokenKind::Bool(false),
            _ => TokenKind::Ident(word.to_string()),
        }
    }

    // ── character helpers ─────────────────────────────────────────────────

    fn current(&self) -> char {
        self.input[self.pos]
    }

    fn peek(&self) -> Option<char> {
        self.input.get(self.pos + 1).copied()
    }

    fn advance(&mut self) {
        self.pos += 1;
        self.col += 1;
    }

    fn advance_line(&mut self) {
        self.pos += 1;
        self.line += 1;
        self.col = 1;
    }

    fn skip_whitespace_and_comments(&mut self) {
        while self.pos < self.input.len() {
            match self.input[self.pos] {
                ' ' | '\t' | '\r' => self.advance(),
                '\n' => self.advance_line(),
                '#' => {
                    // Line comment: skip to end of line.
                    while self.pos < self.input.len() && self.input[self.pos] != '\n' {
                        self.advance();
                    }
                }
                _ => break,
            }
        }
    }

    fn read_word(&mut self) -> String {
        let mut s = String::new();
        while self.pos < self.input.len()
            && (self.input[self.pos].is_alphanumeric() || self.input[self.pos] == '_')
        {
            s.push(self.input[self.pos]);
            self.advance();
        }
        s
    }

    fn read_decimal(&mut self) -> u64 {
        let mut n = 0u64;
        while self.pos < self.input.len() && self.input[self.pos].is_ascii_digit() {
            n = n * 10 + (self.input[self.pos] as u64 - '0' as u64);
            self.advance();
        }
        n
    }

    fn read_hex(&mut self) -> Result<u64, LexError> {
        self.advance(); // '0'
        self.advance(); // 'x' or 'X'
        let start_line = self.line;
        let start_col = self.col;
        let mut n = 0u64;
        let mut digits = 0usize;
        while self.pos < self.input.len() && self.input[self.pos].is_ascii_hexdigit() {
            n = n * 16 + u64::from(self.input[self.pos].to_digit(16).unwrap());
            self.advance();
            digits += 1;
        }
        if digits == 0 {
            return Err(LexError::InvalidHexLiteral(start_line, start_col));
        }
        Ok(n)
    }
}

/// Errors produced by the lexer.
#[derive(Debug, thiserror::Error)]
pub enum LexError {
    #[error("unexpected character '{0}' at line {1}, col {2}")]
    UnexpectedChar(char, usize, usize),
    #[error("invalid hex literal at line {0}, col {1}")]
    InvalidHexLiteral(usize, usize),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokenize(src: &str) -> Vec<TokenKind> {
        Lexer::new(src)
            .tokenize()
            .expect("tokenize failed")
            .into_iter()
            .map(|t| t.kind)
            .collect()
    }

    #[test]
    fn pin_literal_pa1() {
        let toks = tokenize("PA1");
        assert_eq!(toks[0], TokenKind::PinLit('A', 1));
    }

    #[test]
    fn pin_literal_pc13() {
        let toks = tokenize("PC13");
        assert_eq!(toks[0], TokenKind::PinLit('C', 13));
    }

    #[test]
    fn hex_address() {
        let toks = tokenize("0x68");
        assert_eq!(toks[0], TokenKind::Number(0x68));
    }

    #[test]
    fn hex_uppercase() {
        let toks = tokenize("0xFF");
        assert_eq!(toks[0], TokenKind::Number(0xFF));
    }

    #[test]
    fn decimal_number() {
        let toks = tokenize("50");
        assert_eq!(toks[0], TokenKind::Number(50));
    }

    #[test]
    fn keywords() {
        let toks = tokenize("device servo motor sensor gpio");
        assert_eq!(toks[0], TokenKind::Device);
        assert_eq!(toks[1], TokenKind::Servo);
        assert_eq!(toks[2], TokenKind::Motor);
        assert_eq!(toks[3], TokenKind::Sensor);
        assert_eq!(toks[4], TokenKind::Gpio);
    }

    #[test]
    fn field_keywords() {
        let toks = tokenize("pin pwm_channel range frequency_hz pwm_pin dir_pin");
        assert_eq!(toks[0], TokenKind::Pin);
        assert_eq!(toks[1], TokenKind::PwmChannel);
        assert_eq!(toks[2], TokenKind::Range);
        assert_eq!(toks[3], TokenKind::FrequencyHz);
        assert_eq!(toks[4], TokenKind::PwmPin);
        assert_eq!(toks[5], TokenKind::DirPin);
    }

    #[test]
    fn booleans() {
        let toks = tokenize("true false");
        assert_eq!(toks[0], TokenKind::Bool(true));
        assert_eq!(toks[1], TokenKind::Bool(false));
    }

    #[test]
    fn dotdot_range() {
        let toks = tokenize("0..180");
        assert_eq!(toks[0], TokenKind::Number(0));
        assert_eq!(toks[1], TokenKind::DotDot);
        assert_eq!(toks[2], TokenKind::Number(180));
    }

    #[test]
    fn comment_ignored() {
        let toks = tokenize("# this is a comment\ndevice");
        assert_eq!(toks[0], TokenKind::Device);
    }

    #[test]
    fn ident() {
        let toks = tokenize("CLAW_LEFT");
        assert_eq!(toks[0], TokenKind::Ident("CLAW_LEFT".to_string()));
    }

    #[test]
    fn punctuation() {
        let toks = tokenize("{ } :");
        assert_eq!(toks[0], TokenKind::LBrace);
        assert_eq!(toks[1], TokenKind::RBrace);
        assert_eq!(toks[2], TokenKind::Colon);
    }

    #[test]
    fn protocol_values() {
        let toks = tokenize("I2C SPI UART");
        assert_eq!(toks[0], TokenKind::I2C);
        assert_eq!(toks[1], TokenKind::SPI);
        assert_eq!(toks[2], TokenKind::UART);
    }

    #[test]
    fn direction_values() {
        let toks = tokenize("input output");
        assert_eq!(toks[0], TokenKind::Input);
        assert_eq!(toks[1], TokenKind::Output);
    }

    #[test]
    fn pull_values() {
        let toks = tokenize("up down");
        assert_eq!(toks[0], TokenKind::Up);
        assert_eq!(toks[1], TokenKind::Down);
    }
}

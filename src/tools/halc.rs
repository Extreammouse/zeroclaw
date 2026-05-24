//! HAL DSL tools — compile and execute hardware descriptions via zeroclaw-halc.
//!
//! # Tools provided
//!
//! - [`HalcCompileTool`] (`halc_compile`): Runs the halc pipeline in-process and
//!   returns generated Rust source. Available on all platforms.
//!
//! - [`HalcGpioRunTool`] (`halc_gpio_run`): Parses the `.hal` description, extracts
//!   GPIO pin assignments, and controls them directly via `rppal` without any
//!   `cargo run`. Linux only (`#[cfg(target_os = "linux")]`).
//!
//! # Agent usage
//!
//! When a user asks to "blink the LED on GPIO 17", the LLM:
//! 1. Writes a one-liner `.hal` description inline in the tool call
//! 2. Calls `halc_gpio_run` with `action = "blink"`
//! 3. The tool blinks the LED in a background task and returns immediately

use crate::tools::traits::{Tool, ToolResult};
use async_trait::async_trait;
use serde_json::json;
use zeroclaw_halc::{
    analyzer::Analyzer,
    codegen::{CodeGen, HalTarget},
    lexer::Lexer,
    parser::Parser,
};

// ── shared pipeline helper ────────────────────────────────────────────────────

fn run_halc_pipeline(
    hal: &str,
    target: HalTarget,
) -> Result<zeroclaw_halc::ast::Program, String> {
    let tokens = Lexer::new(hal)
        .tokenize()
        .map_err(|e| format!("lex error: {e}"))?;
    let ast = Parser::new(tokens)
        .parse()
        .map_err(|e| format!("parse error: {e}"))?;
    Analyzer::for_target(target)
        .analyze(&ast)
        .map_err(|errs| {
            errs.iter()
                .map(|e| e.to_string())
                .collect::<Vec<_>>()
                .join("; ")
        })?;
    Ok(ast)
}

// ── HalcCompileTool ───────────────────────────────────────────────────────────

/// Compiles a `.hal` hardware description to Rust HAL init code in-process.
///
/// Always available on all platforms (pure Rust, no system deps).
pub struct HalcCompileTool;

#[async_trait]
impl Tool for HalcCompileTool {
    fn name(&self) -> &str {
        "halc_compile"
    }

    fn description(&self) -> &str {
        "Compile a .hal hardware description to Rust HAL init code using the zeroclaw-halc \
        compiler. Use when: user asks to generate hardware init code, wants to see what code \
        would be produced for their hardware, or needs STM32/RPi GPIO boilerplate. \
        Pin format for RPi: PG<BCM_NUM> (e.g. PG17 = BCM GPIO 17). \
        Pin format for STM32: PA<N>, PB<N>, PC<N> (e.g. PA1 = port A pin 1). \
        Example .hal: 'device myboard { gpio LED { pin: PG17  direction: output } }'"
    }

    fn parameters_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "hal": {
                    "type": "string",
                    "description": "Hardware description in .hal DSL format"
                },
                "target": {
                    "type": "string",
                    "enum": ["rpi", "stm32"],
                    "description": "Target platform: 'rpi' for Raspberry Pi (rppal), 'stm32' for STM32 (stm32f4xx-hal). Default: rpi"
                }
            },
            "required": ["hal"]
        })
    }

    async fn execute(&self, args: serde_json::Value) -> anyhow::Result<ToolResult> {
        let hal = match args.get("hal").and_then(|v| v.as_str()) {
            Some(s) if !s.trim().is_empty() => s.to_string(),
            _ => {
                return Ok(ToolResult {
                    success: false,
                    output: String::new(),
                    error: Some("missing required parameter: hal".into()),
                });
            }
        };

        let target = match args.get("target").and_then(|v| v.as_str()).unwrap_or("rpi") {
            "stm32" => HalTarget::Stm32,
            _ => HalTarget::Rpi,
        };

        match run_halc_pipeline(&hal, target.clone()) {
            Ok(ast) => {
                let code = CodeGen::with_target(target).generate(&ast);
                Ok(ToolResult {
                    success: true,
                    output: code,
                    error: None,
                })
            }
            Err(e) => Ok(ToolResult {
                success: false,
                output: String::new(),
                error: Some(e),
            }),
        }
    }
}

// ── HalcGpioRunTool (Linux only via peripheral-rpi feature) ───────────────────

#[cfg(target_os = "linux")]
use std::{collections::HashMap, sync::Arc, time::Duration};

#[cfg(target_os = "linux")]
use tokio::sync::Mutex;

/// Parses a `.hal` description and executes GPIO control via rppal.
///
/// Available on Linux only (requires `/dev/gpiomem`).
/// Blink tasks run in the background and stop after `duration_secs`.
#[cfg(target_os = "linux")]
pub struct HalcGpioRunTool {
    /// Active blink task handles, keyed by BCM pin number.
    tasks: Arc<Mutex<HashMap<u8, tokio::task::JoinHandle<()>>>>,
}

#[cfg(target_os = "linux")]
impl HalcGpioRunTool {
    pub fn new() -> Self {
        HalcGpioRunTool {
            tasks: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

#[cfg(target_os = "linux")]
impl Default for HalcGpioRunTool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "linux")]
#[async_trait]
impl Tool for HalcGpioRunTool {
    fn name(&self) -> &str {
        "halc_gpio_run"
    }

    fn description(&self) -> &str {
        "Execute GPIO hardware control on Raspberry Pi from a .hal description — no compilation \
        needed. Use when: user asks to blink LED, turn GPIO on/off, control hardware. \
        Write a .hal description for the requested hardware and call this tool. \
        IMPORTANT — pin format: PG<BCM_GPIO_NUMBER> (e.g. PG17 = BCM GPIO 17 = physical pin 11). \
        Example .hal for LED on GPIO 17: 'device myboard { gpio LED { pin: PG17  direction: output } }'. \
        Actions: 'blink' (toggles at blink_hz for duration_secs), 'on' (set high), \
        'off' (set low), 'stop' (cancel running blink). \
        Multiple GPIO pins in one .hal are all controlled simultaneously."
    }

    fn parameters_schema(&self) -> serde_json::Value {
        json!({
            "type": "object",
            "properties": {
                "hal": {
                    "type": "string",
                    "description": "Hardware description in .hal DSL format. Use PG<N> for BCM GPIO pins."
                },
                "action": {
                    "type": "string",
                    "enum": ["blink", "on", "off", "stop"],
                    "description": "GPIO action: blink, on (set high), off (set low), stop (cancel blink)"
                },
                "blink_hz": {
                    "type": "number",
                    "description": "Blink frequency in Hz (default: 2.0). Only used when action=blink."
                },
                "duration_secs": {
                    "type": "number",
                    "description": "How long to run in seconds (default: 10, 0 = run until stop). Only used when action=blink."
                }
            },
            "required": ["hal", "action"]
        })
    }

    async fn execute(&self, args: serde_json::Value) -> anyhow::Result<ToolResult> {
        let hal = match args.get("hal").and_then(|v| v.as_str()) {
            Some(s) if !s.trim().is_empty() => s.to_string(),
            _ => {
                return Ok(ToolResult {
                    success: false,
                    output: String::new(),
                    error: Some("missing required parameter: hal".into()),
                });
            }
        };

        let action = args
            .get("action")
            .and_then(|v| v.as_str())
            .unwrap_or("blink")
            .to_string();

        let blink_hz: f64 = args
            .get("blink_hz")
            .and_then(|v| v.as_f64())
            .unwrap_or(2.0)
            .max(0.1)
            .min(50.0);

        let duration_secs: f64 = args
            .get("duration_secs")
            .and_then(|v| v.as_f64())
            .unwrap_or(10.0)
            .max(0.0);

        // Parse and validate the .hal description.
        let ast = match run_halc_pipeline(&hal, HalTarget::Rpi) {
            Ok(a) => a,
            Err(e) => {
                return Ok(ToolResult {
                    success: false,
                    output: String::new(),
                    error: Some(format!("halc error: {e}")),
                });
            }
        };

        // Collect GPIO output pins from the AST.
        let output_pins: Vec<u8> = ast
            .device
            .peripherals
            .iter()
            .filter_map(|p| {
                if let zeroclaw_halc::ast::Peripheral::Gpio(g) = p {
                    if matches!(g.direction, zeroclaw_halc::ast::Direction::Output) {
                        return Some(g.pin.number);
                    }
                }
                None
            })
            .collect();

        if output_pins.is_empty() {
            return Ok(ToolResult {
                success: false,
                output: String::new(),
                error: Some(
                    "No output GPIO pins found in .hal description. \
                    Add 'direction: output' to a gpio block."
                        .into(),
                ),
            });
        }

        let mut tasks = self.tasks.lock().await;

        match action.as_str() {
            "stop" => {
                let mut stopped = Vec::new();
                for pin in &output_pins {
                    if let Some(handle) = tasks.remove(pin) {
                        handle.abort();
                        stopped.push(*pin);
                    }
                }
                let msg = if stopped.is_empty() {
                    "No active blink tasks found for the specified pins.".to_string()
                } else {
                    format!(
                        "Stopped blink on GPIO pin(s): {}",
                        stopped
                            .iter()
                            .map(|p| p.to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                };
                return Ok(ToolResult {
                    success: true,
                    output: msg,
                    error: None,
                });
            }

            "on" | "off" => {
                let level = action == "on";
                let results: Vec<String> = output_pins
                    .iter()
                    .map(|&bcm| {
                        match rppal::gpio::Gpio::new()
                            .and_then(|g| g.get(bcm))
                            .map(|p| {
                                let mut pin = p.into_output();
                                if level {
                                    pin.set_high();
                                } else {
                                    pin.set_low();
                                }
                            }) {
                            Ok(()) => format!("GPIO {bcm} set {action}"),
                            Err(e) => format!("GPIO {bcm} error: {e}"),
                        }
                    })
                    .collect();
                return Ok(ToolResult {
                    success: true,
                    output: results.join("\n"),
                    error: None,
                });
            }

            _ => {
                // "blink" (default)
                let mut started = Vec::new();
                for bcm_pin in output_pins {
                    // Cancel any existing task on this pin.
                    if let Some(old) = tasks.remove(&bcm_pin) {
                        old.abort();
                    }

                    let handle = tokio::spawn(async move {
                        let gpio = match rppal::gpio::Gpio::new() {
                            Ok(g) => g,
                            Err(e) => {
                                tracing::error!("halc_gpio_run: GPIO init failed: {e}");
                                return;
                            }
                        };
                        let pin_handle = match gpio.get(bcm_pin) {
                            Ok(p) => p,
                            Err(e) => {
                                tracing::error!(
                                    "halc_gpio_run: failed to get GPIO {bcm_pin}: {e}"
                                );
                                return;
                            }
                        };
                        let mut pin = pin_handle.into_output();
                        let half_period = Duration::from_secs_f64(0.5 / blink_hz);
                        let run_forever = duration_secs == 0.0;
                        let deadline = if run_forever {
                            None
                        } else {
                            Some(
                                tokio::time::Instant::now()
                                    + Duration::from_secs_f64(duration_secs),
                            )
                        };

                        loop {
                            pin.set_high();
                            tokio::time::sleep(half_period).await;
                            pin.set_low();
                            tokio::time::sleep(half_period).await;

                            if let Some(dl) = deadline {
                                if tokio::time::Instant::now() >= dl {
                                    break;
                                }
                            }
                        }
                        // Ensure pin is low when done.
                        pin.set_low();
                        tracing::info!("halc_gpio_run: blink on GPIO {bcm_pin} finished");
                    });

                    tasks.insert(bcm_pin, handle);
                    started.push(bcm_pin);
                }

                let dur_str = if duration_secs == 0.0 {
                    "until stopped".to_string()
                } else {
                    format!("for {duration_secs}s")
                };

                Ok(ToolResult {
                    success: true,
                    output: format!(
                        "Started blinking GPIO pin(s) {} at {blink_hz:.1}Hz {dur_str}. \
                        Call halc_gpio_run with action='stop' to cancel.",
                        started
                            .iter()
                            .map(|p| format!("BCM {p}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    error: None,
                })
            }
        }
    }
}

//! Human-friendly virtual-LED banner and live captouch tuning bar rendering.

use dabaoski_signal::{SignalEvent, WireFormat};

use crate::DecodedFrame;

/// Render a decoded device frame as a single concise virtual-LED / telemetry line.
pub fn render_event(uptime_ms: u32, event: &SignalEvent) -> String {
    match *event {
        SignalEvent::BootReady { mode } => {
            format!("[BOOT READY] mode={} (t={}ms)", mode.as_str(), uptime_ms)
        }
        SignalEvent::UpPrompt => {
            format!("[UP PROMPT]  Touch or press the key to confirm (t={uptime_ms}ms)")
        }
        SignalEvent::UpConfirmed => {
            format!("[CONFIRMED]  User presence confirmed (t={}ms)", uptime_ms)
        }
        SignalEvent::UpDeclined => {
            format!("[DECLINED]   User presence declined (t={}ms)", uptime_ms)
        }
        SignalEvent::UpCancelled => {
            format!("[CANCELLED]  User presence check cancelled (t={}ms)", uptime_ms)
        }
        SignalEvent::Wink { active: true } => {
            format!("[WINK ON]    Authenticator wink active (t={}ms)", uptime_ms)
        }
        SignalEvent::Wink { active: false } => {
            format!("[WINK OFF]   Authenticator wink ended (t={}ms)", uptime_ms)
        }
        SignalEvent::Fault { code } => {
            format!("[FAULT]      {} (t={}ms)", code.as_str(), uptime_ms)
        }
        SignalEvent::StatusSnapshot {
            mode,
            level,
            max_level,
            blink,
            up_checks,
            up_confirms,
            uptime_ms: snap_up,
        } => format!(
            "[STATUS]     mode={} level={}/{} blink={}x{}/{}ms checks={} confirms={} uptime={}ms",
            mode.as_str(),
            level.as_str(),
            max_level.as_str(),
            blink.count,
            blink.on_ms,
            blink.off_ms,
            up_checks,
            up_confirms,
            snap_up,
        ),
        SignalEvent::LevelInfo { level, max_level } => format!(
            "[LEVEL]      level={} max={} (t={}ms)",
            level.as_str(),
            max_level.as_str(),
            uptime_ms
        ),
        SignalEvent::BlinkInfo { blink } => format!(
            "[BLINK]      count={} on_ms={} off_ms={} (t={}ms)",
            blink.count, blink.on_ms, blink.off_ms, uptime_ms
        ),
        SignalEvent::Ack { cmd } => {
            format!("[ACK]        {} (t={}ms)", cmd.as_str(), uptime_ms)
        }
        SignalEvent::Err { code } => {
            format!("[ERR]        {} (t={}ms)", code.as_str(), uptime_ms)
        }
        SignalEvent::Pong {
            uptime_ms: pong_up,
        } => format!("[PONG]       uptime={}ms", pong_up),
        SignalEvent::CapCalibrated {
            pin,
            baseline,
            threshold,
        } => format!(
            "[CAP CAL]    PB{} base={} thr={} (t={}ms)",
            pin, baseline, threshold, uptime_ms
        ),
        SignalEvent::CapSample {
            pin,
            raw,
            baseline,
            delta,
            threshold,
            touched,
        } => {
            let bar = render_bar(delta, threshold, 10);
            let state = if touched { "TOUCHED" } else { "idle" };
            format!(
                "PB{:<2} raw={:<4} base={:<4} delta=+{:<3} thr={:<2} [{}] {}",
                pin, raw, baseline, delta, threshold, bar, state
            )
        }
        SignalEvent::PrefsSnapshot {
            prefs,
            persisted,
            seq,
        } => format!(
            "[PREFS]      cap_threshold={} cap_debounce={}({}ms) blink={}x{}/{}ms boot_level={} led_dim={} saved={} seq={}",
            prefs.captouch_threshold,
            prefs.captouch_debounce_ticks,
            u16::from(prefs.captouch_debounce_ticks) * 20,
            prefs.blink_count,
            prefs.blink_on_ms,
            prefs.blink_off_ms,
            prefs.boot_signal_level.as_str(),
            prefs.led_dim,
            persisted,
            seq,
        ),
    }
}

/// Format raw wire bytes for `--raw` diagnostics.
pub fn render_raw(frame: &DecodedFrame) -> String {
    match frame.wire {
        WireFormat::Jsonl | WireFormat::Kv => {
            let text = String::from_utf8_lossy(&frame.raw);
            format!("raw({:?}): {}", frame.wire, text.trim_end())
        }
        WireFormat::Postcard => {
            let mut hex = String::with_capacity(frame.raw.len() * 3);
            for (i, b) in frame.raw.iter().enumerate() {
                if i > 0 {
                    hex.push(' ');
                }
                hex.push_str(&format!("{:02x}", b));
            }
            format!("raw(Postcard {}B): {}", frame.raw.len(), hex)
        }
    }
}

fn render_bar(delta: u32, threshold: u32, width: usize) -> String {
    let full_scale = threshold.saturating_mul(2).max(1);
    let filled = ((delta.min(full_scale) as usize) * width) / (full_scale as usize);
    let mut s = String::with_capacity(width);
    for i in 0..width {
        s.push(if i < filled { '#' } else { '.' });
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_virtual_led_and_captouch_tuning_bar() {
        let up = render_event(1234, &SignalEvent::UpPrompt);
        assert_eq!(up, "[UP PROMPT]  Touch or press the key to confirm (t=1234ms)");

        let cap = render_event(
            1254,
            &SignalEvent::CapSample {
                pin: 12,
                raw: 142,
                baseline: 128,
                delta: 14,
                threshold: 5,
                touched: true,
            },
        );
        assert!(cap.contains("PB12"));
        assert!(cap.contains("raw=142"));
        assert!(cap.contains("base=128"));
        assert!(cap.contains("delta=+14"));
        assert!(cap.contains("[##########]"));
        assert!(cap.contains("TOUCHED"));

        let half = render_event(
            1300,
            &SignalEvent::CapSample {
                pin: 1,
                raw: 133,
                baseline: 128,
                delta: 5,
                threshold: 5,
                touched: true,
            },
        );
        assert!(half.starts_with("PB1 "));
        assert!(half.contains("[#####.....]"));

        let prefs_line = render_event(
            2000,
            &SignalEvent::PrefsSnapshot {
                prefs: dabaoski_signal::DevicePrefs::DEFAULT,
                persisted: true,
                seq: 1,
            },
        );
        assert!(prefs_line.contains("[PREFS]"));
        assert!(prefs_line.contains("cap_threshold=5"));
        assert!(prefs_line.contains("cap_debounce=3(60ms)"));
        assert!(prefs_line.contains("blink=0x200/300ms"));
        assert!(prefs_line.contains("boot_level=status"));
        assert!(prefs_line.contains("led_dim=false"));
        assert!(prefs_line.contains("saved=true"));
        assert!(prefs_line.contains("seq=1"));
    }
}

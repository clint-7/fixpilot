use serde_json::Value;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Run a command and return its stdout when it exits successfully before the timeout.
/// The child process is killed when the timeout expires.
pub fn run_cmd(program: &str, args: &[&str], timeout: Duration) -> Option<String> {
    let mut cmd = Command::new(program);
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW keeps helper processes from flashing a console window.
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => return None,
    };
    let mut stdout = child.stdout.take()?;
    let mut stderr = child.stderr.take()?;
    let out_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    let err_handle = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf);
        buf
    });

    let start = Instant::now();
    let mut status = None;
    loop {
        match child.try_wait() {
            Ok(Some(s)) => {
                status = Some(s);
                break;
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => break,
        }
    }
    let out = out_handle.join().unwrap_or_default();
    let err = err_handle.join().unwrap_or_default();
    let text = String::from_utf8_lossy(&out).to_string();
    match status {
        Some(s) if s.success() => Some(text),
        _ => {
            if text.trim().is_empty() {
                let e = String::from_utf8_lossy(&err);
                if !e.trim().is_empty() {
                    eprintln!("[fixpilot] {} failed: {}", program, e.trim().chars().take(300).collect::<String>());
                }
                None
            } else {
                Some(text)
            }
        }
    }
}

pub fn unix_now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

/// Parse JSON from process output that may contain a UTF-8 BOM or leading noise.
pub fn parse_json_output(text: &str) -> Option<Value> {
    let cleaned = text.trim_start_matches('\u{feff}').trim();
    if cleaned.is_empty() {
        return None;
    }
    if let Ok(v) = serde_json::from_str::<Value>(cleaned) {
        return Some(v);
    }
    // Some Windows PowerShell hosts print warnings before the JSON body.
    let start = cleaned.find(['{', '['])?;
    let end = cleaned.rfind(['}', ']'])?;
    if end <= start {
        return None;
    }
    serde_json::from_str::<Value>(&cleaned[start..=end]).ok()
}

pub fn json_array(v: Value) -> Vec<Value> {
    match v {
        Value::Null => vec![],
        Value::Array(items) => items,
        Value::Object(_) => vec![v],
        _ => vec![],
    }
}

fn scalar_string(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else {
                Some(t.to_string())
            }
        }
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// Case-insensitive property lookup (PowerShell and CIM use mixed casing).
fn prop<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    let obj = v.as_object()?;
    if let Some(found) = obj.get(key) {
        return Some(found);
    }
    let lower = key.to_lowercase();
    obj.iter().find(|(k, _)| k.to_lowercase() == lower).map(|(_, val)| val)
}

pub fn get_str(v: &Value, key: &str) -> Option<String> {
    prop(v, key).and_then(scalar_string)
}

pub fn get_f64(v: &Value, key: &str) -> Option<f64> {
    match prop(v, key)? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

pub fn get_u64(v: &Value, key: &str) -> Option<u64> {
    get_f64(v, key).and_then(|f| if f >= 0.0 { Some(f.round() as u64) } else { None })
}

pub fn get_bool(v: &Value, key: &str) -> Option<bool> {
    match prop(v, key)? {
        Value::Bool(b) => Some(*b),
        Value::Number(n) => Some(n.as_i64().unwrap_or(0) != 0),
        Value::String(s) => match s.trim().to_lowercase().as_str() {
            "true" | "1" | "yes" => Some(true),
            "false" | "0" | "no" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

pub fn get_string_list(v: &Value, key: &str) -> Vec<String> {
    match prop(v, key) {
        Some(Value::Array(items)) => items.iter().filter_map(scalar_string).collect(),
        Some(other) => scalar_string(other).into_iter().collect(),
        None => vec![],
    }
}

/// PowerShell `ConvertTo-Json` returns a bare object when a command finds one item.
pub fn force_array_wrap(v: Value) -> Value {
    match v {
        Value::Object(_) => Value::Array(vec![v]),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_json_with_noise_and_bom() {
        let text = "\u{feff}WARNING: something\r\n[{\"Name\":\"CPU\",\"MaxClockSpeed\":3600}]\r\n";
        let v = parse_json_output(text).expect("json");
        let arr = json_array(v);
        assert_eq!(arr.len(), 1);
        assert_eq!(get_str(&arr[0], "name").as_deref(), Some("CPU"));
        assert_eq!(get_u64(&arr[0], "maxclockSpeed"), Some(3600));
    }

    #[test]
    fn handles_single_object_and_nulls() {
        let v = parse_json_output("{\"A\": null, \"B\": \" x \", \"C\": [\"1\", 2]}").unwrap();
        assert_eq!(get_str(&v, "A"), None);
        assert_eq!(get_str(&v, "b").as_deref(), Some("x"));
        assert_eq!(get_string_list(&v, "C"), vec!["1".to_string(), "2".to_string()]);
        let arr = json_array(v.clone());
        assert_eq!(arr.len(), 1);
    }
}

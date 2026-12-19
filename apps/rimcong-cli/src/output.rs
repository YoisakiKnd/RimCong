use serde_json::{Value, json};
use std::io::{IsTerminal, stdout};
use unicode_width::UnicodeWidthStr;

#[derive(Default)]
pub struct Output {
    pub data: Value,
    pub warnings: Vec<String>,
    pub blocked: bool,
    pub code: u8,
}
impl Output {
    pub fn new(data: Value) -> Self {
        Self {
            data,
            ..Self::default()
        }
    }
    pub fn emit(&self, json_mode: bool, no_color: bool, strict: bool) -> u8 {
        let status = if self.code != 0 {
            self.code
        } else if self.blocked {
            3
        } else if strict && !self.warnings.is_empty() {
            4
        } else {
            0
        };
        if json_mode {
            println!(
                "{}",
                json!({"data":self.data,"warnings":self.warnings,"exit_code":status})
            );
            return status;
        }
        let color = !no_color && std::env::var_os("NO_COLOR").is_none() && stdout().is_terminal();
        show(&self.data, color);
        for warning in &self.warnings {
            eprintln!(
                "{}",
                styled(
                    &format!("! {warning}"),
                    if self.blocked { "31" } else { "33" },
                    color
                )
            );
        }
        status
    }
}
fn styled(s: &str, style: &str, color: bool) -> String {
    let safe: String = s.chars().filter(|c| !c.is_control()).collect();
    if color {
        format!("\x1b[{style}m{safe}\x1b[0m")
    } else {
        safe
    }
}
fn cell(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "-".into(),
        _ => v.to_string(),
    }
}
fn table(rows: Vec<Vec<String>>, color: bool) {
    let mut widths = vec![0; rows[0].len()];
    for row in &rows {
        for (w, s) in widths.iter_mut().zip(row) {
            *w = (*w).max(s.width())
        }
    }
    for (n, row) in rows.iter().enumerate() {
        let mut line = String::new();
        for (w, s) in widths.iter().zip(row) {
            line.push_str(s);
            line.push_str(&" ".repeat(w - s.width() + 2));
        }
        println!("{}", styled(line.trim_end(), "1;36", color && n == 0));
    }
}
fn show(v: &Value, color: bool) {
    match v {
        Value::Object(map) => {
            for (name, v) in map {
                let key = styled(name, "1;36", color);
                if v.is_array() || v.is_object() {
                    println!("{key}");
                    show(v, color)
                } else {
                    println!("{key}  {}", styled(&cell(v), "0", false))
                }
            }
        }
        Value::Array(values) if values.first().is_some_and(Value::is_object) => {
            let keys: Vec<_> = values[0].as_object().unwrap().keys().cloned().collect();
            let mut rows = vec![keys.clone()];
            rows.extend(
                values
                    .iter()
                    .map(|v| keys.iter().map(|k| cell(&v[k])).collect()),
            );
            table(rows, color)
        }
        Value::Array(values) => {
            if values.is_empty() {
                println!("(empty)")
            }
            for item in values {
                show(item, color)
            }
        }
        _ => {
            let s = cell(v);
            let code = if s.starts_with('+') {
                "32"
            } else if s.starts_with('−') {
                "31"
            } else {
                "0"
            };
            println!("{}", styled(&s, code, color && code != "0"));
        }
    }
}

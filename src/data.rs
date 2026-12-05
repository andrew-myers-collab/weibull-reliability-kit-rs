//! Read life data (failures and suspensions) from CSV text.

use crate::fmt::py_str_repr;

/// One unit: its time and whether it failed (false = suspension).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Record {
    pub time: f64,
    pub failed: bool,
}

impl Record {
    pub fn new(time: f64, failed: bool) -> Record {
        Record { time, failed }
    }
}

/// A finding: rule ID, level (error, warning, info), and message.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    pub id: String,
    pub level: String,
    pub message: String,
}

impl Finding {
    pub fn new(id: &str, level: &str, message: String) -> Finding {
        Finding {
            id: id.to_string(),
            level: level.to_string(),
            message,
        }
    }
}

const REQUIRED: [&str; 3] = ["unit_id", "time", "status"];

/// Sort by time; at equal time, failures come before suspensions.
pub fn sort_records(records: &mut Vec<Record>) {
    records.sort_by(|a, b| a.time.total_cmp(&b.time).then(b.failed.cmp(&a.failed)));
}

/// Split CSV text into rows (comma, double quotes, "" escape, any line end).
/// An empty line gives an empty row.
pub fn csv_rows(text: &str) -> Vec<Vec<String>> {
    let chars: Vec<char> = text.chars().collect();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut field_start = true;
    let mut row_started = false;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_quotes {
            if c == '"' {
                if i + 1 < chars.len() && chars[i + 1] == '"' {
                    field.push('"');
                    i += 1;
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && field_start {
            in_quotes = true;
            field_start = false;
            row_started = true;
        } else if c == ',' {
            row.push(std::mem::take(&mut field));
            field_start = true;
            row_started = true;
        } else if c == '\r' || c == '\n' {
            if c == '\r' && i + 1 < chars.len() && chars[i + 1] == '\n' {
                i += 1;
            }
            if row_started {
                row.push(std::mem::take(&mut field));
            }
            rows.push(std::mem::take(&mut row));
            field_start = true;
            row_started = false;
        } else {
            field.push(c);
            field_start = false;
            row_started = true;
        }
        i += 1;
    }
    if row_started {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// Remove "_" digit separators the way Python float() and int() accept them:
/// each "_" must sit between two digits.
fn without_separators(s: &str) -> Option<String> {
    if !s.contains('_') {
        return Some(s.to_string());
    }
    let chars: Vec<char> = s.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c == '_' {
            let left = i > 0 && chars[i - 1].is_ascii_digit();
            let right = i + 1 < chars.len() && chars[i + 1].is_ascii_digit();
            if !left || !right {
                return None;
            }
        }
    }
    Some(chars.iter().filter(|c| **c != '_').collect())
}

/// Parse a float with the rules of Python float() (blank is an error).
pub fn parse_float(s: &str) -> Option<f64> {
    let t = without_separators(s.trim())?;
    if t.is_empty() {
        return None;
    }
    t.parse::<f64>().ok()
}

fn parse_int(s: &str) -> Option<i64> {
    let t = without_separators(s.trim())?;
    t.parse::<i64>().ok()
}

/// Parse CSV text into sorted, expanded records, or return the error findings.
pub fn parse_records(text: &str) -> Result<Vec<Record>, Vec<Finding>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let rows = csv_rows(text);
    if rows.is_empty() {
        return Err(vec![Finding::new("WB001", "error", "file is empty".to_string())]);
    }
    let header: Vec<String> = rows[0].iter().map(|h| h.trim().to_lowercase()).collect();
    let missing: Vec<&str> = REQUIRED
        .iter()
        .filter(|c| !header.iter().any(|h| h == *c))
        .copied()
        .collect();
    if !missing.is_empty() {
        let msg = format!("missing column(s): {}", missing.join(", "));
        return Err(vec![Finding::new("WB001", "error", msg)]);
    }
    // First position of each column name.
    let column = |name: &str| header.iter().position(|h| h == name);

    let mut errors: Vec<Finding> = Vec::new();
    let mut records: Vec<Record> = Vec::new();
    for (idx, row) in rows.iter().enumerate().skip(1) {
        let line = idx + 1;
        if row.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }
        let cell = |name: &str| -> String {
            match column(name) {
                Some(pos) if pos < row.len() => row[pos].trim().to_string(),
                _ => String::new(),
            }
        };
        let time_text = cell("time");
        let time = match parse_float(&time_text) {
            Some(t) if t.is_finite() => t,
            _ => {
                let msg = format!("line {}: bad time {}", line, py_str_repr(&time_text));
                errors.push(Finding::new("WB001", "error", msg));
                continue;
            }
        };
        let status_text = cell("status");
        let status = status_text.to_uppercase();
        if status != "F" && status != "S" {
            let msg = format!("line {}: status {} is not F or S", line, py_str_repr(&status_text));
            errors.push(Finding::new("WB001", "error", msg));
            continue;
        }
        let count_text = cell("count");
        let count = if count_text.is_empty() {
            1
        } else {
            match parse_int(&count_text) {
                Some(n) => n,
                None => {
                    let msg = format!("line {}: bad count {}", line, py_str_repr(&count_text));
                    errors.push(Finding::new("WB001", "error", msg));
                    continue;
                }
            }
        };
        if time <= 0.0 {
            errors.push(Finding::new("WB002", "error", format!("line {}: time must be > 0", line)));
            continue;
        }
        if count < 1 {
            errors.push(Finding::new("WB002", "error", format!("line {}: count must be >= 1", line)));
            continue;
        }
        for _ in 0..count {
            records.push(Record::new(time, status == "F"));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    sort_records(&mut records);
    Ok(records)
}

/// Read a CSV file into sorted records, or return the error findings.
pub fn read_csv(path: &str) -> Result<Vec<Record>, Vec<Finding>> {
    match std::fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => parse_records(&text),
            Err(_) => Err(vec![Finding::new(
                "WB001",
                "error",
                "cannot read file: file is not UTF-8 text".to_string(),
            )]),
        },
        Err(e) => {
            let reason = match e.kind() {
                std::io::ErrorKind::NotFound => "No such file or directory".to_string(),
                std::io::ErrorKind::PermissionDenied => "Permission denied".to_string(),
                _ => e.to_string(),
            };
            Err(vec![Finding::new("WB001", "error", format!("cannot read file: {}", reason))])
        }
    }
}

/// Number of failures in the records.
pub fn failure_count(records: &[Record]) -> usize {
    records.iter().filter(|r| r.failed).count()
}

/// Return a WB003 finding if no fit is possible, else None.
pub fn check_fit_possible(records: &[Record]) -> Option<Finding> {
    let failures = failure_count(records);
    if failures < 2 {
        let msg = format!("fewer than 2 failures ({}); no fit", failures);
        return Some(Finding::new("WB003", "error", msg));
    }
    let mut times: Vec<f64> = records.iter().filter(|r| r.failed).map(|r| r.time).collect();
    times.sort_by(|a, b| a.total_cmp(b));
    times.dedup();
    if times.len() < 2 {
        return Some(Finding::new("WB003", "error", "all failures at one time; no fit".to_string()));
    }
    None
}

//! Timestamped log lines on stdout, and the optional CSV request log.

use std::{
    fs::{File, OpenOptions},
    io::{self, Write},
    path::Path,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

/// The current UTC time as `2026-12-12T13:45:01Z`.
pub fn timestamp() -> String {
    format_time(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs()),
    )
}

/// `seconds` since 1970 as `2026-12-12T13:45:01Z`.
fn format_time(seconds: u64) -> String {
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

/// Prints a line with the current time in front.
#[macro_export]
macro_rules! log {
    ($($argument:tt)*) => {
        println!("{} {}", $crate::log::timestamp(), format_args!($($argument)*))
    };
}

/// `text` without control characters, so client data cannot forge log lines or send terminal escapes.
pub fn printable(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect()
}

/// One answered request, as written to the log.
pub struct Entry<'a> {
    pub number: u64,
    pub client: &'a str,
    pub version: &'a str,
    pub machine: &'a str,
    /// `ok`, or the error code.
    pub result: &'a str,
    pub multiplier: Option<u64>,
    pub ticks: Option<u64>,
    pub milliseconds: u128,
}

/// Appends one CSV line per request, for counting requests over time.
pub struct RequestLog(Mutex<File>);

const HEADER: &str = "time,request,client,version,machine,result,multiplier,ticks,milliseconds";

impl RequestLog {
    pub fn open(path: &Path) -> io::Result<RequestLog> {
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        if file.metadata()?.len() == 0 {
            writeln!(file, "{HEADER}")?;
        }
        Ok(RequestLog(Mutex::new(file)))
    }

    pub fn write(&self, entry: &Entry) {
        let field = |text: &str| format!("\"{}\"", printable(text).replace('"', "\"\""));
        let optional = |value: Option<u64>| value.map_or(String::new(), |value| value.to_string());
        let line = format!(
            "{},{},{},{},{},{},{},{},{}\n",
            timestamp(),
            entry.number,
            field(entry.client),
            field(entry.version),
            field(entry.machine),
            entry.result,
            optional(entry.multiplier),
            optional(entry.ticks),
            entry.milliseconds
        );
        let mut file = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Err(error) = file.write_all(line.as_bytes()) {
            crate::log!("could not write the request log: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::format_time;

    #[test]
    fn formats_utc_dates() {
        assert_eq!(format_time(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_time(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(format_time(1_765_542_896), "2025-12-12T12:34:56Z");
        assert_eq!(format_time(4_107_542_399), "2100-02-28T23:59:59Z");
    }
}

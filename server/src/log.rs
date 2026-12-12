//! Timestamped log lines on stdout, and the optional CSV request log.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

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

/// Longest text taken from a client into one log field, in characters.
pub const MAX_FIELD: usize = 200;

/// [`printable`], cut to [`MAX_FIELD`] characters so a log line stays short whatever a client sends.
pub fn field(text: &str) -> String {
    let mut field = printable(&text.chars().take(MAX_FIELD).collect::<String>());
    if text.chars().nth(MAX_FIELD).is_some() {
        field.push('…');
    }
    field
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
///
/// When the file reaches its size limit it is renamed to `<file>.1` (replacing the previous one) and a new file is
/// started, so the log never takes more than twice the limit on disk.
pub struct RequestLog {
    path: PathBuf,
    max_bytes: u64,
    file: Mutex<Current>,
}

struct Current {
    file: File,
    bytes: u64,
}

const HEADER: &str = "time,request,client,version,machine,result,multiplier,ticks,milliseconds";

/// Default size limit of one request log file: about 600,000 requests.
pub const DEFAULT_MAX_BYTES: u64 = 64 << 20;

impl RequestLog {
    pub fn open(path: &Path, max_bytes: u64) -> io::Result<RequestLog> {
        let file = Self::open_file(path)?;
        Ok(RequestLog {
            path: path.to_path_buf(),
            max_bytes: max_bytes.max(1024),
            file: Mutex::new(file),
        })
    }

    fn open_file(path: &Path) -> io::Result<Current> {
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        let mut bytes = file.metadata()?.len();
        if bytes == 0 {
            writeln!(file, "{HEADER}")?;
            bytes = HEADER.len() as u64 + 1;
        }
        Ok(Current { file, bytes })
    }

    /// The number of the last request logged, from the newest line of the log or, right after a rotation, of the
    /// previous file. Request numbers carry on across restarts and rotations, so this is the lifetime total.
    pub fn last_number(&self) -> u64 {
        [self.path.clone(), self.previous_path()]
            .iter()
            .find_map(|path| last_number_in(path))
            .unwrap_or(0)
    }

    /// The previous file, `<file>.1`.
    pub fn previous_path(&self) -> PathBuf {
        let mut name = self.path.clone().into_os_string();
        name.push(".1");
        name.into()
    }

    pub fn write(&self, entry: &Entry) {
        let quoted = |text: &str| format!("\"{}\"", field(text).replace('"', "\"\""));
        let optional = |value: Option<u64>| value.map_or(String::new(), |value| value.to_string());
        let line = format!(
            "{},{},{},{},{},{},{},{},{}\n",
            timestamp(),
            entry.number,
            quoted(entry.client),
            quoted(entry.version),
            quoted(entry.machine),
            entry.result,
            optional(entry.multiplier),
            optional(entry.ticks),
            entry.milliseconds
        );
        let mut current = self
            .file
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if current.bytes + line.len() as u64 > self.max_bytes
            && let Err(error) = self.rotate(&mut current)
        {
            crate::log!("could not start a new request log: {error}");
            return;
        }
        match current.file.write_all(line.as_bytes()) {
            Ok(()) => current.bytes += line.len() as u64,
            Err(error) => crate::log!("could not write the request log: {error}"),
        }
    }

    fn rotate(&self, current: &mut Current) -> io::Result<()> {
        std::fs::rename(&self.path, self.previous_path())?;
        *current = Self::open_file(&self.path)?;
        crate::log!(
            "request log full ({} MB), previous requests are in {}",
            self.max_bytes >> 20,
            self.previous_path().display()
        );
        Ok(())
    }
}

/// The request number of the last line of the log file at `path`, if it has one.
fn last_number_in(path: &Path) -> Option<u64> {
    let mut file = File::open(path).ok()?;
    // Lines are at most a few hundred bytes, so the last one is in the final 4 KB.
    let length = file.metadata().ok()?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(4096)))
        .ok()?;
    let mut tail = String::new();
    file.read_to_string(&mut tail).ok()?;
    tail.lines()
        .rev()
        .find_map(|line| line.split(',').nth(1)?.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::format_time;

    #[test]
    fn printable_removes_control_characters() {
        assert_eq!(
            super::printable("a\nb\x1b[31mc\td"),
            "a\u{fffd}b\u{fffd}[31mc\u{fffd}d"
        );
        assert_eq!(super::printable("Schön"), "Schön");
    }

    #[test]
    fn request_log_writes_csv() {
        let path =
            std::env::temp_dir().join(format!("recipe-optimizer-log-{}.csv", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let log = super::RequestLog::open(&path, super::DEFAULT_MAX_BYTES).unwrap();
        let entry = |number, machine, result, multiplier| super::Entry {
            number,
            client: "10.0.0.1",
            version: "2.9.2",
            machine,
            result,
            multiplier,
            ticks: multiplier.map(|_| 20),
            milliseconds: 3,
        };
        log.write(&entry(1, "Industrial \"Press\", old", "ok", Some(16)));
        log.write(&entry(2, "Evil\nline", "recipe_not_found", None));
        drop(log);
        // Reopening appends without a second header.
        super::RequestLog::open(&path, super::DEFAULT_MAX_BYTES)
            .unwrap()
            .write(&entry(3, "Extruder", "ok", Some(1)));

        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 4, "{text}");
        assert_eq!(lines[0], super::HEADER);
        assert!(
            lines[1].ends_with(
                ",1,\"10.0.0.1\",\"2.9.2\",\"Industrial \"\"Press\"\", old\",ok,16,20,3"
            ),
            "{}",
            lines[1]
        );
        assert!(
            lines[2]
                .ends_with(",2,\"10.0.0.1\",\"2.9.2\",\"Evil\u{fffd}line\",recipe_not_found,,,3"),
            "{}",
            lines[2]
        );
        assert!(lines[3].contains(",3,"));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn request_numbers_survive_restarts_and_rotation() {
        let path =
            std::env::temp_dir().join(format!("recipe-optimizer-count-{}.csv", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let log = super::RequestLog::open(&path, 2048).unwrap();
        let _ = std::fs::remove_file(log.previous_path());
        assert_eq!(log.last_number(), 0, "a new log");
        let entry = |number| super::Entry {
            number,
            client: "10.0.0.1",
            version: "2.9.2",
            machine: "Industrial Extrusion Machine",
            result: "ok",
            multiplier: Some(1),
            ticks: Some(1),
            milliseconds: 0,
        };
        for number in 1..=40 {
            log.write(&entry(number));
        }
        assert!(log.previous_path().exists(), "rotated");
        assert_eq!(
            super::RequestLog::open(&path, 2048).unwrap().last_number(),
            40
        );

        // Right after a rotation the new file has only its header; the count comes from the previous file.
        std::fs::write(&path, format!("{}\n", super::HEADER)).unwrap();
        assert!(super::RequestLog::open(&path, 2048).unwrap().last_number() >= 1);
        std::fs::remove_file(log.previous_path()).unwrap();
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn fields_are_cut_short() {
        let long = "x".repeat(10_000);
        let field = super::field(&long);
        assert_eq!(field.chars().count(), super::MAX_FIELD + 1);
        assert!(field.ends_with('…'));
        assert_eq!(super::field("Steel"), "Steel");
    }

    #[test]
    fn request_log_stays_within_its_limit() {
        let path = std::env::temp_dir().join(format!(
            "recipe-optimizer-rotate-{}.csv",
            std::process::id()
        ));
        let log = super::RequestLog::open(&path, 4096).unwrap();
        let _ = std::fs::remove_file(log.previous_path());
        let huge = "m".repeat(100_000);
        for number in 0..500 {
            log.write(&super::Entry {
                number,
                client: "10.0.0.1",
                version: &huge,
                machine: &huge,
                result: "ok",
                multiplier: Some(1),
                ticks: Some(1),
                milliseconds: 0,
            });
        }
        let current = std::fs::metadata(&path).unwrap().len();
        let previous = std::fs::metadata(log.previous_path()).unwrap().len();
        assert!(
            current <= 4096 && previous <= 4096,
            "{current} and {previous} bytes"
        );
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with("time,request,"),
            "a new file starts with the header"
        );
        assert!(
            text.lines().last().unwrap().contains(",499,"),
            "the newest request is kept"
        );
        std::fs::remove_file(log.previous_path()).unwrap();
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn formats_utc_dates() {
        assert_eq!(format_time(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_time(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(format_time(1_765_542_896), "2025-12-12T12:34:56Z");
        assert_eq!(format_time(4_107_542_399), "2100-02-28T23:59:59Z");
    }
}

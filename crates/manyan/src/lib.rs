//! Check a TLA⁺ specification with [Manyan](https://github.com/soasme/manyan),
//! in this process, and get what it found as values.
//!
//! ```no_run
//! let outcome = manyan::check("DieHard.tla".as_ref(), &manyan::Options::default()).unwrap();
//! assert_eq!(outcome.status, manyan::Status::Safety);
//! ```

use std::ffi::{CStr, CString, c_char, c_int};
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Mutex;

use manyan_sys as sys;

/// How a check ended: the exit statuses TLC reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Assumption,
    Deadlock,
    Safety,
    Liveness,
    Assert,
    Eval,
    SafetyEval,
    LivenessEval,
    Parse,
    Config,
    Error(i32),
}

impl Status {
    fn from_code(code: c_int) -> Self {
        match code {
            sys::MANYAN_OK => Self::Ok,
            sys::MANYAN_VIOLATION_ASSUMPTION => Self::Assumption,
            sys::MANYAN_VIOLATION_DEADLOCK => Self::Deadlock,
            sys::MANYAN_VIOLATION_SAFETY => Self::Safety,
            sys::MANYAN_VIOLATION_LIVENESS => Self::Liveness,
            sys::MANYAN_VIOLATION_ASSERT => Self::Assert,
            sys::MANYAN_FAILURE_EVAL => Self::Eval,
            sys::MANYAN_FAILURE_SAFETY_EVAL => Self::SafetyEval,
            sys::MANYAN_FAILURE_LIVENESS_EVAL => Self::LivenessEval,
            sys::MANYAN_ERROR_PARSE => Self::Parse,
            sys::MANYAN_ERROR_CONFIG => Self::Config,
            other => Self::Error(other),
        }
    }
}

/// A TLA⁺ value. Sets and functions are in TLC's order: sorted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Str(String),
    /// A model value, by name.
    Model(String),
    Tuple(Vec<Value>),
    /// A function or record: its keys and values. A record's keys are strings.
    Function(Vec<(Value, Value)>),
    Set(Vec<Value>),
    /// Any other value, as TLC prints it.
    Other(String),
}

impl Value {
    /// The value of a record's field.
    pub fn field(&self, name: &str) -> Option<&Value> {
        match self {
            Value::Function(pairs) => pairs.iter().find(|(k, _)| matches!(k, Value::Str(s) if s == name)).map(|(_, v)| v),
            _ => None,
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fn list(f: &mut fmt::Formatter<'_>, open: &str, items: &[Value], close: &str) -> fmt::Result {
            f.write_str(open)?;
            for (i, v) in items.iter().enumerate() {
                if i > 0 {
                    f.write_str(", ")?;
                }
                write!(f, "{v}")?;
            }
            f.write_str(close)
        }
        match self {
            Value::Bool(b) => f.write_str(if *b { "TRUE" } else { "FALSE" }),
            Value::Int(i) => write!(f, "{i}"),
            Value::Str(s) => write!(f, "{s:?}"),
            Value::Model(s) | Value::Other(s) => f.write_str(s),
            Value::Tuple(items) => list(f, "<<", items, ">>"),
            Value::Set(items) => list(f, "{", items, "}"),
            Value::Function(pairs) => {
                f.write_str("(")?;
                for (i, (k, v)) in pairs.iter().enumerate() {
                    if i > 0 {
                        f.write_str(" @@ ")?;
                    }
                    write!(f, "{k} :> {v}")?;
                }
                f.write_str(")")
            }
        }
    }
}

/// What to check, as `manyan.h`'s `ManyanOptions`, for the options a
/// program embedding Manyan needs.
#[derive(Debug, Clone)]
pub struct Options {
    /// The model configuration; `None` for the spec's `.cfg` beside it.
    pub config: Option<PathBuf>,
    pub check_deadlock: bool,
    /// Processes expanding states; 0 or 1 for one.
    pub workers: u32,
    /// Expressions checked as invariants after the configuration's.
    pub invariants: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self { config: None, check_deadlock: true, workers: 1, invariants: Vec::new() }
    }
}

/// What a check found.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub status: Status,
    /// The first counterexample, each state a record of the variables.
    pub states: Vec<Value>,
    /// The step into each state, as `TLCGet("action")` gives it; with a
    /// loop, one more steps back.
    pub actions: Vec<Value>,
    /// The state, from 1, the last steps back to; `None` for none.
    pub loop_to: Option<usize>,
    /// The invariants and properties violated.
    pub violated: Vec<String>,
    pub generated: Option<u64>,
    pub distinct: Option<u64>,
    pub left: Option<u64>,
    pub depth: Option<u64>,
    /// TLC's report, as the executable prints it.
    pub output: String,
}

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// A path or expression holds a NUL byte.
    Nul,
    /// Out of memory loading the standard modules.
    Init,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::Nul => f.write_str("a path or expression holds a NUL byte"),
            Error::Init => f.write_str("out of memory loading Manyan's standard modules"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Manyan checks one model at a time in a process, and prints to standard
/// output, which a check takes while it runs.
static LOCK: Mutex<()> = Mutex::new(());

/// Check the module at `spec` (with or without `.tla`). Its report is in
/// `Outcome::output`, not on standard output. Checks in one process run one
/// at a time.
pub fn check(spec: &Path, options: &Options) -> Result<Outcome, Error> {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let c = |s: &str| CString::new(s).map_err(|_| Error::Nul);
    let spec_c = c(&spec.to_string_lossy())?;
    let config_c = options.config.as_ref().map(|p| c(&p.to_string_lossy())).transpose()?;
    let invariants_c: Vec<CString> = options.invariants.iter().map(|s| c(s)).collect::<Result<_, _>>()?;
    let mut invariants: Vec<*const c_char> = invariants_c.iter().map(|s| s.as_ptr()).collect();
    invariants.push(ptr::null());

    if unsafe { sys::manyan_std_init() } != 0 {
        return Err(Error::Init);
    }
    let mut result: sys::ManyanResult = unsafe { std::mem::zeroed() };
    let mut opts: sys::ManyanOptions = unsafe { std::mem::zeroed() };
    opts.spec = spec_c.as_ptr();
    opts.config = config_c.as_ref().map_or(ptr::null(), |s| s.as_ptr());
    opts.check_deadlock = options.check_deadlock as c_int;
    opts.workers = options.workers as c_int;
    opts.invariants = invariants.as_ptr();
    opts.result = &mut result;

    let capture = Capture::start()?;
    let code = unsafe { sys::manyan_check(&opts) };
    let output = capture.finish()?;

    let list = |p: *const *mut sys::ManyanValue, n: usize| -> Vec<Value> {
        if p.is_null() { Vec::new() } else { (0..n).map(|i| unsafe { value(*p.add(i)) }).collect() }
    };
    let loop_to = (result.loop_ > 0).then_some(result.loop_);
    let mut violated = Vec::new();
    if !result.violated.is_null() {
        let mut i = 0;
        loop {
            let p = unsafe { *result.violated.add(i) };
            if p.is_null() {
                break;
            }
            violated.push(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned());
            i += 1;
        }
    }
    let count = |n: i64| u64::try_from(n).ok();
    Ok(Outcome {
        status: Status::from_code(code),
        states: list(result.states, result.length),
        actions: list(result.actions, result.length + loop_to.is_some() as usize),
        loop_to,
        violated,
        generated: count(result.generated),
        distinct: count(result.distinct),
        left: count(result.left),
        depth: count(result.depth),
        output,
    })
}

unsafe fn text(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

unsafe fn value(v: *mut sys::ManyanValue) -> Value {
    unsafe {
        match sys::manyan_kind(v) {
            sys::MANYAN_BOOL => Value::Bool(sys::manyan_is_true(v) != 0),
            sys::MANYAN_INT => Value::Int(sys::manyan_int_value(v)),
            sys::MANYAN_STRING => {
                let mut n = 0;
                let p = sys::manyan_string_value(v, &mut n);
                Value::Str(String::from_utf8_lossy(std::slice::from_raw_parts(p.cast::<u8>(), n)).into_owned())
            }
            sys::MANYAN_MODEL => Value::Model(text(sys::manyan_print(v))),
            sys::MANYAN_TUPLE => Value::Tuple((0..sys::manyan_size(v)).map(|i| value(sys::manyan_value(v, i))).collect()),
            sys::MANYAN_FUNCTION => {
                Value::Function((0..sys::manyan_size(v)).map(|i| (value(sys::manyan_key(v, i)), value(sys::manyan_value(v, i)))).collect())
            }
            sys::MANYAN_SET => {
                let e = sys::manyan_elements(v);
                if e.is_null() {
                    Value::Other(text(sys::manyan_print(v)))
                } else {
                    Value::Set((0..sys::manyan_size(e)).map(|i| value(sys::manyan_element(e, i))).collect())
                }
            }
            _ => Value::Other(text(sys::manyan_print(v))),
        }
    }
}

/// Standard output, sent to a file while a check runs.
struct Capture {
    saved: c_int,
    file: std::fs::File,
}

impl Capture {
    fn start() -> std::io::Result<Self> {
        use std::os::fd::AsRawFd;
        let file = tempfile()?;
        unsafe {
            libc::fflush(ptr::null_mut());
            let saved = libc::dup(1);
            if saved < 0 || libc::dup2(file.as_raw_fd(), 1) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(Self { saved, file })
        }
    }

    fn finish(mut self) -> std::io::Result<String> {
        use std::io::Seek;
        unsafe {
            libc::fflush(ptr::null_mut());
            libc::dup2(self.saved, 1);
            libc::close(self.saved);
        }
        let mut out = String::new();
        self.file.seek(std::io::SeekFrom::Start(0))?;
        self.file.read_to_string(&mut out)?;
        Ok(out)
    }
}

fn tempfile() -> std::io::Result<std::fs::File> {
    let dir = std::env::temp_dir();
    for i in 0..1000u32 {
        let path = dir.join(format!("manyan-{}-{i}.out", std::process::id()));
        match std::fs::OpenOptions::new().read(true).write(true).create_new(true).open(&path) {
            Ok(f) => {
                let _ = std::fs::remove_file(&path);
                return Ok(f);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::other("no temporary file"))
}

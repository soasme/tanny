//! Raw bindings to `manyan.h` and `manyan-std.h`, field for field. See the
//! `manyan` crate for a safe interface.
#![allow(non_camel_case_types)]

use std::ffi::{c_char, c_double, c_int, c_long, c_longlong, c_void};

pub const MANYAN_OK: c_int = 0;
pub const MANYAN_ERROR_SYSTEM: c_int = 1;
pub const MANYAN_VIOLATION_ASSUMPTION: c_int = 10;
pub const MANYAN_VIOLATION_DEADLOCK: c_int = 11;
pub const MANYAN_VIOLATION_SAFETY: c_int = 12;
pub const MANYAN_VIOLATION_LIVENESS: c_int = 13;
pub const MANYAN_VIOLATION_ASSERT: c_int = 14;
pub const MANYAN_FAILURE_EVAL: c_int = 75;
pub const MANYAN_FAILURE_SAFETY_EVAL: c_int = 76;
pub const MANYAN_FAILURE_LIVENESS_EVAL: c_int = 77;
pub const MANYAN_ERROR_PARSE: c_int = 150;
pub const MANYAN_ERROR_CONFIG: c_int = 151;
pub const MANYAN_ERROR: c_int = 255;

#[repr(C)]
pub struct ManyanValue {
    _private: [u8; 0],
}

#[repr(C)]
pub struct ManyanCall {
    _private: [u8; 0],
}

#[repr(C)]
pub struct ManyanResult {
    pub length: usize,
    pub states: *const *mut ManyanValue,
    pub actions: *const *mut ManyanValue,
    pub loop_: usize,
    pub violated: *const *const c_char,
    pub generated: i64,
    pub distinct: i64,
    pub left: i64,
    pub depth: i64,
}

#[repr(C)]
pub struct ManyanOptions {
    pub spec: *const c_char,
    pub config: *const c_char,
    pub check_deadlock: c_int,
    pub dump: *const c_char,
    pub dump_actions: c_int,
    pub dump_text: c_int,
    pub nowarning: c_int,
    pub difftrace: c_int,
    pub view: c_int,
    pub keep_going: c_int,
    pub stack: c_int,
    pub user_file: *const c_char,
    pub workers: c_int,
    pub simulate: c_int,
    pub generate: c_int,
    pub traces: c_long,
    pub depth: c_long,
    pub seed: c_longlong,
    pub seed_given: c_int,
    pub fp: c_int,
    pub aril: c_longlong,
    pub trace_file: *const c_char,
    pub properties: *const *const c_char,
    pub symbolic: c_int,
    pub length: c_long,
    pub length_given: c_int,
    pub cinit: *const c_char,
    pub max_error: c_long,
    pub run_dir: *const c_char,
    pub typecheck: c_int,
    pub lint: c_int,
    pub fmt: c_int,
    pub invariants: *const *const c_char,
    pub postconditions: *const *const c_char,
    pub dump_trace: *const c_char,
    pub dump_traces: *const *const c_char,
    pub no_te_spec: c_int,
    pub metadir: *const c_char,
    pub fpmem: c_double,
    pub checkpoint: c_double,
    pub recover: *const c_char,
    pub gzip: c_int,
    pub messages_as_errors: *const c_char,
    pub result: *mut ManyanResult,
}

pub const MANYAN_BOOL: c_int = 0;
pub const MANYAN_INT: c_int = 1;
pub const MANYAN_STRING: c_int = 2;
pub const MANYAN_MODEL: c_int = 3;
pub const MANYAN_TUPLE: c_int = 4;
pub const MANYAN_FUNCTION: c_int = 5;
pub const MANYAN_SET: c_int = 6;
pub const MANYAN_OTHER: c_int = 7;

pub type ManyanNative = unsafe extern "C" fn(call: *mut ManyanCall, args: *mut *mut ManyanValue) -> *mut ManyanValue;
pub const MANYAN_LAZY: c_int = -1;

unsafe extern "C" {
    pub fn manyan_check(options: *const ManyanOptions) -> c_int;
    pub fn manyan_std_init() -> c_int;
    pub fn manyan_define(module: *const c_char, name: *const c_char, arity: c_int, f: ManyanNative, java: *const c_char) -> c_int;
    pub fn manyan_module(name: *const c_char, text: *const c_char) -> c_int;

    pub fn manyan_kind(v: *mut ManyanValue) -> c_int;
    pub fn manyan_bool(b: c_int) -> *mut ManyanValue;
    pub fn manyan_int(i: i64) -> *mut ManyanValue;
    pub fn manyan_string(s: *const c_char, n: usize) -> *mut ManyanValue;
    pub fn manyan_tuple(n: usize, elems: *const *mut ManyanValue) -> *mut ManyanValue;
    pub fn manyan_function(n: usize, keys: *const *mut ManyanValue, values: *const *mut ManyanValue) -> *mut ManyanValue;
    pub fn manyan_record(n: usize, names: *const *mut ManyanValue, values: *const *mut ManyanValue) -> *mut ManyanValue;
    pub fn manyan_set(n: usize, elems: *const *mut ManyanValue) -> *mut ManyanValue;
    pub fn manyan_is_true(v: *mut ManyanValue) -> c_int;
    pub fn manyan_int_value(v: *mut ManyanValue) -> i64;
    pub fn manyan_string_value(v: *mut ManyanValue, len: *mut usize) -> *const c_char;
    pub fn manyan_size(v: *mut ManyanValue) -> usize;
    pub fn manyan_key(v: *mut ManyanValue, i: usize) -> *mut ManyanValue;
    pub fn manyan_value(v: *mut ManyanValue, i: usize) -> *mut ManyanValue;
    pub fn manyan_field(record: *mut ManyanValue, name: *const c_char) -> *mut ManyanValue;
    pub fn manyan_elements(set: *mut ManyanValue) -> *mut ManyanValue;
    pub fn manyan_element(elements: *mut ManyanValue, i: usize) -> *mut ManyanValue;
    pub fn manyan_compare(a: *mut ManyanValue, b: *mut ManyanValue) -> c_int;
    pub fn manyan_print(v: *mut ManyanValue) -> *const c_char;
    pub fn manyan_to_string(v: *mut ManyanValue) -> *const c_char;
    pub fn manyan_class(v: *mut ManyanValue) -> *const c_char;
    pub fn manyan_alloc(n: usize) -> *mut c_void;
    pub fn manyan_arg(call: *mut ManyanCall, i: c_int) -> *mut ManyanValue;
    pub fn manyan_effect(call: *mut ManyanCall);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_match_the_header() {
        // pointers, ints and longs as manyan.h lays them out on an LP64 target
        if cfg!(target_pointer_width = "64") && !cfg!(windows) {
            assert_eq!(std::mem::size_of::<ManyanResult>(), 72);
        }
    }
}

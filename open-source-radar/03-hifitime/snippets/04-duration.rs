use hifitime::prelude::*;
use core::str::FromStr;
let d = 5.minutes() + 7.minutes() + 35.nanoseconds();
assert_eq!(format!("{d}"), "12 min 35 ns");
let d_enum = 12 * Unit::Minute + 35.0 * Unit::Nanosecond;
let d_from_str = Duration::from_str("12 min 35 ns").unwrap();
assert_eq!(d, d_from_str);

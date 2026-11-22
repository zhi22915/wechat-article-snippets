use hifitime::prelude::*;
use core::str::FromStr;
let epoch = Epoch::from_gregorian_utc(2000, 2, 29, 14, 57, 29, 37);
let epoch_from_str = Epoch::from_str("2000-02-29T14:57:29.000000037 UTC").unwrap();
assert_eq!(epoch, epoch_from_str);
let epoch_tai = Epoch::from_gregorian_tai(2000, 2, 29, 14, 57, 29, 37);
let num_leap_s = epoch - epoch_tai;
assert_eq!(format!("{num_leap_s}"), "32 s");  // 显示 UTC 与 TAI 之间的闰秒数
assert_eq!(epoch.to_gpst_days(), 7359.623402777777);  // 转到 GPST

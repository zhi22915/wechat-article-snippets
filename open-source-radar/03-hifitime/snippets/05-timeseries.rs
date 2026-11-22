use hifitime::prelude::*;
let start = Epoch::from_gregorian_utc_at_midnight(2017, 1, 14);
let end = start + 12.hours();
let step = 2.hours();
let time_series = TimeSeries::inclusive(start, end, step);
let mut cnt = 0;
for epoch in time_series {
    cnt += 1
}
assert_eq!(cnt, 7)  // 半天里 7 个两小时点，含起止

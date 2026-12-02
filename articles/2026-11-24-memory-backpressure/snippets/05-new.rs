#[global_allocator]
static GLOBAL: tikv_jemallocator::Jemalloc = tikv_jemallocator::Jemalloc;

static ALLOCATED: Sample = Sample::new();
static ACTIVE:    Sample = Sample::new();
static RESIDENT:  Sample = Sample::new();
static RETAINED:  Sample = Sample::new();

/// 自上次采集以来，某个 jemalloc 统计量的最新值、最小值和最大值
struct Sample {
    last: AtomicU64,
    min:  AtomicU64,
    max:  AtomicU64,
}

impl Sample {
    const fn new() -> Self {
        Self {
            last: AtomicU64::new(0),
            min:  AtomicU64::new(u64::MAX),
            max:  AtomicU64::new(0),
        }
    }

    fn record(&self, value: Result<usize, tikv_jemalloc_ctl::Error>) {
        if let Ok(value) = value {
            self.last.store(value as u64, Relaxed);
            self.min.fetch_min(value as u64, Relaxed);
            self.max.fetch_max(value as u64, Relaxed);
        }
    }

    /// 读出极值并复位，供下一个窗口使用。
    /// 窗口内若没有采样，就回退到最新值。
    fn take(&self, extremum: &AtomicU64, empty: u64) -> u64 {
        match extremum.swap(empty, Relaxed) {
            v if v == empty => self.last.load(Relaxed),
            v => v,
        }
    }

    /// 导出 name、name.min 和 name.max 三个 gauge
    fn register(&'static self, name: &str) {
        let meter = global::meter("my-service");
        let gauge = |name: String, read: fn(&Sample) -> u64| {
            meter
                .u64_observable_gauge(name)
                .with_unit("By")
                .with_callback(move |obs| obs.observe(read(self), &[]))
                .build();
        };
        gauge(name.to_owned(), |s| s.last.load(Relaxed));
        gauge(format!("{name}.min"), |s| s.take(&s.min, u64::MAX));
        gauge(format!("{name}.max"), |s| s.take(&s.max, 0));
    }
}

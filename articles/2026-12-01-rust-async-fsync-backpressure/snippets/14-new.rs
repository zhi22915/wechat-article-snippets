use std::sync::Arc;
use tokio::sync::Semaphore;

const BUDGET: usize = 256 * 1024 * 1024;  // 256 MiB 在途写预算

struct BudgetLimiter {
    bytes: Arc<Semaphore>,
}

impl BudgetLimiter {
    fn new() -> Self {
        Self { bytes: Arc::new(Semaphore::new(BUDGET)) }
    }

    async fn write(&self, path: &str, data: &[u8]) -> io::Result<()> {
        let need = data.len().min(BUDGET) as u32;
        let permit = self.bytes.clone()
            .acquire_many_owned(need).await.unwrap();
        let r = self.do_write(path, data).await;
        drop(permit);   // 归还字节
        r
    }
}

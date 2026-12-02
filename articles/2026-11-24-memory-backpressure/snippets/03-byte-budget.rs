const MAX_BODY_SIZE: usize = 5 * 1024 * 1024;
const BYTE_BUDGET: usize = 1024 * 1024 * 1024;

/// 每字节一个 permit，所有请求共享
static BUDGET: Semaphore = Semaphore::const_new(BYTE_BUDGET);

/// 从预算里预留体积，预算耗尽就回 503。
/// 用 .layer(middleware::from_fn(byte_budget)) 挂到路由上。
async fn byte_budget(req: Request, next: Next) -> Response {
    let size = req
        .headers()
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse().ok())
        // 没有 Content-Length（分块传输）时，按最坏情况预留
        .unwrap_or(MAX_BODY_SIZE)
        .min(MAX_BODY_SIZE);

    let Ok(_permit) = BUDGET.try_acquire_many(size as u32) else {
        return (StatusCode::SERVICE_UNAVAILABLE, [(header::RETRY_AFTER, "1")]).into_response();
    };
    // permit 被 drop 时，字节自动归还
    next.run(req).await
}

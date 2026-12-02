/// 只要 jemalloc 占用的 resident 超过 MAX_MEMORY，就回 503 + Retry-After
async fn memory_limiter(req: Request, next: Next) -> Response {
    if RESIDENT.last.load(Relaxed) > MAX_MEMORY {
        return (StatusCode::SERVICE_UNAVAILABLE, [(header::RETRY_AFTER, "1")]).into_response();
    }
    next.run(req).await
}

async fn ingest(body: Bytes) -> StatusCode {
    let _ = body;
    // 校验并转发到下游...
    StatusCode::ACCEPTED
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 配置 OTEL SDK 和 jemalloc
    let app = Router::new()
        .route("/ingest", post(ingest))
        // 加上内存限界层
        .layer(middleware::from_fn(memory_limiter));
    Ok(())
}

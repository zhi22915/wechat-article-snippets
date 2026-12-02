const MAX_CONCURRENT_REQUESTS: usize = 1000;
const MAX_BODY_SIZE: usize = 5 * 1024 * 1024;

#[tokio::main]
async fn main() {
    let app = Router::new().route("/ingest", post(ingest)).layer(
        ServiceBuilder::new()
            // 过载时回 503 + Retry-After
            .layer(HandleErrorLayer::new(|_: BoxError| async {
                (StatusCode::SERVICE_UNAVAILABLE, [(header::RETRY_AFTER, "1")])
            }))
            // 没有空位时直接拒绝，而不是排队
            .load_shed()
            // 所有路由共用一个信号量
            .layer(GlobalConcurrencyLimitLayer::new(MAX_CONCURRENT_REQUESTS))
            // 先解压，让限额作用在解压后的大小上
            .layer(RequestDecompressionLayer::new())
            .layer(RequestBodyLimitLayer::new(MAX_BODY_SIZE))
            // 禁用 axum 默认的 2 MiB 限制，否则会盖掉我们的设置
            .layer(DefaultBodyLimit::disable()),
    );

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn ingest(body: Bytes) -> StatusCode {
    // 每个请求最多缓冲 MAX_BODY_SIZE 字节
    let _ = body;
    StatusCode::ACCEPTED
}

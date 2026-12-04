match tokio::time::timeout(Duration::from_millis(300), barrier.wait()).await {
    Ok(result) => println!("放行，leader={}", result.is_leader()),
    Err(_) => println!("栅栏超时，参与方可能没到齐"),
}

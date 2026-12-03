match tokio::time::timeout(Duration::from_millis(300), barrier.wait()).await {
    Ok(_) => println!("栅栏放行"),
    Err(_) => println!("栅栏超时，参与方可能没到齐"),
}

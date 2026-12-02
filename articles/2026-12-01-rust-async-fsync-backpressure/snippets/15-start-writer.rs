use tokio::sync::mpsc;

struct WriteReq { path: String, data: Vec<u8>, done: oneshot::Sender<io::Result<()>> }

fn start_writer(mut rx: mpsc::Receiver<WriteReq>) {
    std::thread::spawn(move || {
        while let Some(req) = rx.blocking_recv() {
            // 攒一批同目录请求，一次 sync_data 覆盖多个文件
            let result = write_and_sync(&req.path, &req.data);
            let _ = req.done.send(result);
        }
    });
}

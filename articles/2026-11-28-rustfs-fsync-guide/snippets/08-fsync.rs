let mut batch: Vec<DstDirFsyncWaiter> = {
    let mut group_state = group.inner.lock();
    group_state.pending.drain(..).collect()
};
// ... 一次 dir_file.sync_all() ...
for waiter in batch {
    let _ = waiter.result_tx.send(result.clone());
}

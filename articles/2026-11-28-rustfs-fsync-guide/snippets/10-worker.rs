// Keep warm draining workers per disk/lane and spin briefly in user space
// before exiting `spawn_blocking` so back-to-back stages of `PUT` and `DELETE`
// on the same drive do not thrash Tokio's `BlockingPool` (`futex_wake`/`futex_wait`),
// while allowing concurrent fsync callers to enter the kernel simultaneously and
// coalesce in the filesystem journal (`jbd2`/`xfs` group commit).

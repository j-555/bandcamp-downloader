use crate::Res;
use std::thread;

// each worker owns its request and each destination is reserved before starting.
pub fn map<T: Sync, R: Send>(
    items: &[T],
    limit: usize,
    work: impl Fn(&T) -> R + Sync,
) -> Res<Vec<R>> {
    let mut out = Vec::with_capacity(items.len());
    if items.len() == 1 || limit == 1 {
        out.extend(items.iter().map(work));
        return Ok(out);
    }
    for batch in items.chunks(limit) {
        thread::scope(|scope| -> Res<()> {
            let mut threads = vec![];
            for item in batch {
                let t = thread::Builder::new()
                    .spawn_scoped(scope, || work(item))
                    .map_err(|e| e.to_string())?;
                threads.push(t);
            }
            for t in threads {
                out.push(t.join().map_err(|_| "worker failed")?)
            }
            Ok(())
        })?;
    }
    Ok(out)
}

//! Optional, non-destructive benchmark modules.
//! CPU and RAM tests use pure computation; the storage test writes one temporary file and deletes it.
//! Every test checks a stop flag and never touches system settings, files or hardware configuration.

use crate::model::*;
use crate::util::unix_now;
use std::fs::{File, OpenOptions};
use std::hint::black_box;
use std::io::{Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use sysinfo::System;

fn conditions(kind: &str) -> Vec<String> {
    vec![
        format!("Test: {}", kind),
        format!("Operating system: {}", System::long_os_version().or_else(System::name).unwrap_or_else(|| "unknown".into())),
        format!("Platform: {}", std::env::consts::OS),
        format!("Logical CPUs available: {}", std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)),
        "FixPilot version 1.0.0".into(),
        "Results depend on background load, power mode, temperature and (for storage) the file system and cache.".into(),
    ]
}

fn base_result(kind: &str, label: &str, unit: &str, started: Instant) -> BenchmarkResult {
    BenchmarkResult {
        id: uuid::Uuid::new_v4().to_string(),
        kind: kind.into(),
        label: label.into(),
        score: 0.0,
        score_unit: unit.into(),
        duration_ms: started.elapsed().as_millis() as u64,
        stopped: false,
        metrics: vec![],
        conditions: conditions(kind),
        created_at: unix_now(),
    }
}

// ---------------------------------------------------------------------------
// CPU benchmark
// ---------------------------------------------------------------------------

fn cpu_worker(deadline: Instant, cancel: &AtomicBool, seed: u64) -> u64 {
    let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut iters: u64 = 0;
    while Instant::now() < deadline {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        for _ in 0..4096 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x = x.wrapping_mul(0x2545_F491_4F6C_DD1D);
            x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
        }
        black_box(x);
        iters += 4096;
    }
    iters
}

pub fn cpu_benchmark(cancel: Arc<AtomicBool>) -> BenchmarkResult {
    let started = Instant::now();
    let mut result = base_result("cpu", "CPU benchmark", "Mops/s", started);
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    // Guard against very high core counts making the test too heavy.
    let threads = threads.clamp(1, 32);

    // Phase 1: single thread for 1.5 seconds.
    let solo_deadline = Instant::now() + Duration::from_millis(1500);
    let solo_start = Instant::now();
    let solo_iters = cpu_worker(solo_deadline, &cancel, 1);
    let solo_secs = solo_start.elapsed().as_secs_f64().max(0.001);
    let single_score = solo_iters as f64 / 1_000_000.0 / solo_secs;

    if cancel.load(Ordering::Relaxed) {
        result.stopped = true;
        result.score = single_score;
        result.duration_ms = started.elapsed().as_millis() as u64;
        result.metrics = vec![
            BenchmarkMetric { label: "Single-core throughput".into(), value: format!("{:.1} Mops/s", single_score) },
            BenchmarkMetric { label: "State".into(), value: "Stopped by user after the single-core phase".into() },
        ];
        return result;
    }

    // Phase 2: all threads for 4 seconds.
    let multi_deadline = Instant::now() + Duration::from_millis(4000);
    let multi_start = Instant::now();
    let mut handles = vec![];
    for t in 0..threads {
        let c = cancel.clone();
        handles.push(std::thread::spawn(move || cpu_worker(multi_deadline, &c, 100 + t as u64)));
    }
    let mut total_iters: u64 = 0;
    for h in handles {
        total_iters += h.join().unwrap_or(0);
    }
    let multi_secs = multi_start.elapsed().as_secs_f64().max(0.001);
    let multi_score = total_iters as f64 / 1_000_000.0 / multi_secs;

    result.stopped = cancel.load(Ordering::Relaxed);
    result.score = multi_score;
    result.score_unit = "Mops/s (all threads)".into();
    result.duration_ms = started.elapsed().as_millis() as u64;
    result.metrics = vec![
        BenchmarkMetric { label: "Single-core throughput".into(), value: format!("{:.1} Mops/s", single_score) },
        BenchmarkMetric { label: "Multi-core throughput".into(), value: format!("{:.1} Mops/s across {} thread(s)", multi_score, threads) },
        BenchmarkMetric { label: "Scaling".into(), value: format!("{:.2}x vs single core", if single_score > 0.0 { multi_score / single_score } else { 0.0 }) },
        BenchmarkMetric { label: "Workload".into(), value: "xorshift64 + multiply-add integer mix in registers (1 Mops = 1 million loop iterations)".into() },
    ];
    if result.stopped {
        result.metrics.push(BenchmarkMetric { label: "State".into(), value: "Stopped early by user; score covers the completed time".into() });
    }
    result
}

// ---------------------------------------------------------------------------
// RAM benchmark
// ---------------------------------------------------------------------------

pub fn ram_benchmark(cancel: Arc<AtomicBool>) -> BenchmarkResult {
    let started = Instant::now();
    let mut result = base_result("ram", "RAM benchmark", "GB/s", started);
    let mut sys = System::new();
    sys.refresh_memory();
    let total = sys.total_memory();
    let mut buffer_bytes = ((total / 16) as usize).clamp(32 * 1024 * 1024, 128 * 1024 * 1024);
    buffer_bytes -= buffer_bytes % (1024 * 1024);
    let chunk = 4 * 1024 * 1024usize.min(buffer_bytes).max(1024 * 1024);
    let mut src = vec![0u8; buffer_bytes];
    for (i, b) in src.iter_mut().enumerate().step_by(4096) {
        *b = (i % 251) as u8;
    }
    let mut dst = vec![0u8; buffer_bytes];
    let deadline = Instant::now() + Duration::from_millis(3000);
    let mut bytes_copied: u64 = 0;
    let mut passes: u64 = 0;
    let mut offset = 0usize;
    while Instant::now() < deadline && !cancel.load(Ordering::Relaxed) {
        let end = (offset + chunk).min(buffer_bytes);
        dst[offset..end].copy_from_slice(&src[offset..end]);
        bytes_copied += (end - offset) as u64;
        offset = if end >= buffer_bytes { 0 } else { end };
        if offset == 0 {
            passes += 1;
            black_box(&dst);
        }
    }
    let secs = started.elapsed().as_secs_f64().max(0.001);
    let gbps = bytes_copied as f64 / 1_000_000_000.0 / secs;
    // Verify the copy is real so the compiler cannot remove the work.
    let ok = dst.iter().zip(src.iter()).all(|(a, b)| a == b);
    let stopped = cancel.load(Ordering::Relaxed);
    result.stopped = stopped;
    result.score = gbps;
    result.duration_ms = started.elapsed().as_millis() as u64;
    result.metrics = vec![
        BenchmarkMetric { label: "Copy bandwidth".into(), value: format!("{:.2} GB/s (1 GB = 1,000,000,000 bytes)", gbps) },
        BenchmarkMetric { label: "Buffer size".into(), value: format!("{} MiB source + {} MiB destination", buffer_bytes / 1_048_576, buffer_bytes / 1_048_576) },
        BenchmarkMetric { label: "Full passes".into(), value: passes.to_string() },
        BenchmarkMetric { label: "Data verified".into(), value: if ok { "Yes".into() } else { "No (unexpected)".into() } },
    ];
    if stopped {
        result.metrics.push(BenchmarkMetric { label: "State".into(), value: "Stopped early by user; score covers the completed time".into() });
    }
    result
}

// ---------------------------------------------------------------------------
// Storage benchmark
// ---------------------------------------------------------------------------

pub fn storage_benchmark(cancel: Arc<AtomicBool>) -> Result<BenchmarkResult, String> {
    let started = Instant::now();
    let mut result = base_result("storage", "Storage benchmark", "MB/s (write)", started);
    let dir = std::env::temp_dir();
    let path = dir.join(format!("fixpilot-bench-{}.bin", uuid::Uuid::new_v4()));
    let total_bytes: usize = 64 * 1024 * 1024;
    let chunk: usize = 1024 * 1024;
    let data = vec![0xA5u8; chunk];

    let outcome = (|| -> Result<(f64, f64, bool), String> {
        let mut file: File = OpenOptions::new().create_new(true).read(true).write(true).open(&path).map_err(|e| format!("Could not create the temporary benchmark file in {}: {}", dir.display(), e))?;
        // ---- Write ----
        let w_start = Instant::now();
        let mut written = 0usize;
        let mut stopped = false;
        while written < total_bytes {
            if cancel.load(Ordering::Relaxed) {
                stopped = true;
                break;
            }
            let n = chunk.min(total_bytes - written);
            file.write_all(&data[..n]).map_err(|e| format!("Write failed: {}", e))?;
            written += n;
        }
        let mut write_secs = w_start.elapsed().as_secs_f64().max(0.001);
        // Flush to the device so cached writes are included in the result.
        if !stopped {
            let f_start = Instant::now();
            file.sync_all().map_err(|e| format!("Flush failed: {}", e))?;
            write_secs += f_start.elapsed().as_secs_f64();
        }
        let write_mb_s = written as f64 / 1_048_576.0 / write_secs;

        // ---- Read ----
        let mut read_mb_s = 0.0;
        if !stopped {
            file.seek(SeekFrom::Start(0)).map_err(|e| format!("Seek failed: {}", e))?;
            let mut buf = vec![0u8; chunk];
            let r_start = Instant::now();
            let mut read_total = 0usize;
            loop {
                if cancel.load(Ordering::Relaxed) {
                    stopped = true;
                    break;
                }
                let n = file.read(&mut buf).map_err(|e| format!("Read failed: {}", e))?;
                if n == 0 {
                    break;
                }
                read_total += n;
                black_box(&buf[..n]);
            }
            let r_secs = r_start.elapsed().as_secs_f64().max(0.001);
            read_mb_s = read_total as f64 / 1_048_576.0 / r_secs;
        }
        Ok((write_mb_s, read_mb_s, stopped))
    })();

    // Always remove the temporary file.
    let _ = std::fs::remove_file(&path);

    let (write_mb_s, read_mb_s, stopped) = outcome?;
    result.stopped = stopped;
    result.score = write_mb_s;
    result.duration_ms = started.elapsed().as_millis() as u64;
    result.metrics = vec![
        BenchmarkMetric { label: "Write speed (with flush)".into(), value: format!("{:.1} MB/s", write_mb_s) },
        BenchmarkMetric { label: "Read speed".into(), value: if read_mb_s > 0.0 { format!("{:.1} MB/s", read_mb_s) } else { "Skipped".into() } },
        BenchmarkMetric { label: "Test file size".into(), value: "64 MiB (deleted after the test)".into() },
        BenchmarkMetric { label: "Temporary folder".into(), value: dir.to_string_lossy().to_string() },
        BenchmarkMetric { label: "Note".into(), value: "Temporary folder may be RAM-backed or cached by the OS; results show that mount, not always the physical drive.".into() },
    ];
    if stopped {
        result.metrics.push(BenchmarkMetric { label: "State".into(), value: "Stopped early by user; score covers the completed time".into() });
    }
    Ok(result)
}

pub fn run(kind: &str, cancel: Arc<AtomicBool>) -> Result<BenchmarkResult, String> {
    match kind {
        "cpu" => Ok(cpu_benchmark(cancel)),
        "ram" => Ok(ram_benchmark(cancel)),
        "storage" => storage_benchmark(cancel),
        other => Err(format!("Unknown benchmark: {}", other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn storage_benchmark_runs_and_cleans_up() {
        let cancel = Arc::new(AtomicBool::new(false));
        let before: usize = std::fs::read_dir(std::env::temp_dir()).map(|d| d.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("fixpilot-bench-")).count()).unwrap_or(0);
        let r = storage_benchmark(cancel).expect("storage benchmark");
        assert!(r.score > 0.0 && r.score.is_finite());
        assert_eq!(r.kind, "storage");
        let after: usize = std::fs::read_dir(std::env::temp_dir()).map(|d| d.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("fixpilot-bench-")).count()).unwrap_or(0);
        assert_eq!(before, after, "temporary benchmark file must be deleted");
    }

    #[test]
    fn cancelled_benchmark_stops_early() {
        let cancel = Arc::new(AtomicBool::new(true));
        let r = cpu_benchmark(cancel.clone());
        assert!(r.stopped);
        let r2 = ram_benchmark(cancel);
        assert!(r2.stopped);
    }

    #[test]
    fn unknown_kind_is_an_error() {
        assert!(run("gpu", Arc::new(AtomicBool::new(false))).is_err());
    }
}

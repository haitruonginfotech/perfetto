//! Âm thanh: core đẩy mẫu (tần số của core) -> chuyển về 48 kHz -> hàng đợi -> thiết bị kéo ra.
//! Android dùng AAudio. Nhịp chạy game được chỉnh nhẹ theo độ đầy hàng đợi để không hụt / tràn tiếng.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const OUT_RATE: u32 = 48_000;
const TARGET_MS: f64 = 80.0;
const MAX_MS: f64 = 250.0;

struct Inner {
    queue: VecDeque<i16>,
    in_rate: f64,
    pos: f64,
    prev: [i16; 2],
}

pub struct AudioOut {
    inner: Mutex<Inner>,
    paused: AtomicBool,
}

impl Default for AudioOut {
    fn default() -> Self { Self::new() }
}

impl AudioOut {
    pub fn new() -> Self {
        AudioOut {
            inner: Mutex::new(Inner { queue: VecDeque::with_capacity(OUT_RATE as usize), in_rate: 48_000.0, pos: 0.0, prev: [0, 0] }),
            paused: AtomicBool::new(false),
        }
    }

    pub fn set_input_rate(&self, rate: f64) {
        if rate > 1000.0 {
            self.inner.lock().unwrap().in_rate = rate;
        }
    }

    pub fn set_paused(&self, p: bool) {
        self.paused.store(p, Ordering::Relaxed);
        if p {
            self.inner.lock().unwrap().queue.clear();
        }
    }

    /// Mẫu xen kẽ L,R ở tần số của core. Nội suy tuyến tính sang 48 kHz.
    pub fn push(&self, samples: &[i16]) {
        let mut g = self.inner.lock().unwrap();
        let step = g.in_rate / OUT_RATE as f64;
        let n = samples.len() / 2;
        let mut pos = g.pos;
        let mut prev = g.prev;
        let mut out = Vec::with_capacity((n as f64 / step) as usize * 2 + 4);
        let mut i = 0usize;
        while i < n {
            let cur = [samples[i * 2], samples[i * 2 + 1]];
            while pos < 1.0 {
                for c in 0..2 {
                    out.push((prev[c] as f64 + (cur[c] as f64 - prev[c] as f64) * pos) as i16);
                }
                pos += step;
            }
            pos -= 1.0;
            prev = cur;
            i += 1;
        }
        g.pos = pos;
        g.prev = prev;
        g.queue.extend(out);
        let max = (MAX_MS / 1000.0 * OUT_RATE as f64 * 2.0) as usize;
        while g.queue.len() > max {
            g.queue.pop_front();
        }
    }

    /// Thiết bị âm thanh lấy mẫu (xen kẽ stereo). Thiếu thì bù im lặng.
    pub fn pull(&self, out: &mut [i16]) {
        if self.paused.load(Ordering::Relaxed) {
            out.fill(0);
            return;
        }
        let mut g = self.inner.lock().unwrap();
        for o in out.iter_mut() {
            *o = g.queue.pop_front().unwrap_or(0);
        }
    }

    /// > 1: chạy chậm lại một chút (hàng đợi đầy), < 1: nhanh lên (sắp hụt). Tối đa ±0.5%.
    pub fn pacing_factor(&self) -> f64 {
        let fill = self.inner.lock().unwrap().queue.len() as f64 / 2.0 / OUT_RATE as f64 * 1000.0;
        1.0 + ((fill - TARGET_MS) / TARGET_MS * 0.005).clamp(-0.005, 0.005)
    }

    pub fn queued_ms(&self) -> f64 {
        self.inner.lock().unwrap().queue.len() as f64 / 2.0 / OUT_RATE as f64 * 1000.0
    }
}

#[cfg(target_os = "android")]
pub mod device {
    use super::{AudioOut, OUT_RATE};
    use ndk::audio::{AudioCallbackResult, AudioDirection, AudioFormat, AudioPerformanceMode, AudioSharingMode, AudioStream, AudioStreamBuilder};
    use std::sync::Arc;

    pub struct Device(#[allow(dead_code)] AudioStream);
    // Luồng AAudio chỉ được giữ (để không bị huỷ) và huỷ; không gọi hàm nào từ luồng khác.
    unsafe impl Send for Device {}
    unsafe impl Sync for Device {}

    pub fn start(out: Arc<AudioOut>) -> anyhow::Result<Device> {
        let stream = AudioStreamBuilder::new()?
            .direction(AudioDirection::Output)
            .format(AudioFormat::PCM_I16)
            .channel_count(2)
            .sample_rate(OUT_RATE as i32)
            .performance_mode(AudioPerformanceMode::LowLatency)
            .sharing_mode(AudioSharingMode::Shared)
            .data_callback(Box::new(move |_s, data, frames| {
                let buf = unsafe { std::slice::from_raw_parts_mut(data as *mut i16, frames as usize * 2) };
                out.pull(buf);
                AudioCallbackResult::Continue
            }))
            .open_stream()?;
        stream.request_start()?;
        Ok(Device(stream))
    }
}

#[cfg(not(target_os = "android"))]
pub mod device {
    use super::AudioOut;
    use std::sync::Arc;
    /// Máy tính (test): không phát tiếng, chỉ rút hàng đợi theo thời gian thực.
    pub struct Device(std::sync::Arc<std::sync::atomic::AtomicBool>);
    impl Drop for Device {
        fn drop(&mut self) { self.0.store(true, std::sync::atomic::Ordering::Relaxed); }
    }
    pub fn start(out: Arc<AudioOut>) -> anyhow::Result<Device> {
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let s2 = stop.clone();
        std::thread::spawn(move || {
            let mut buf = vec![0i16; 960];
            while !s2.load(std::sync::atomic::Ordering::Relaxed) {
                out.pull(&mut buf);
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        });
        Ok(Device(stop))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resample_rate() {
        let a = AudioOut::new();
        a.set_input_rate(32_000.0);
        a.push(&vec![1000i16; 32_000 * 2]); // 1 giây
        let ms = a.queued_ms();
        assert!(ms > 240.0 && ms <= 250.5, "{ms}"); // bị cắt ở 250 ms
        let mut buf = vec![0i16; 100];
        a.pull(&mut buf);
        assert!(buf.iter().all(|&s| s == 1000));
    }
}

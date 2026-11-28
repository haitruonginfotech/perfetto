//! Tay cầm / remote -> nút RetroPad theo cổng người chơi.
//! Mỗi tay cầm được gán cổng theo thứ tự bấm nút lần đầu (người 1, người 2...). Remote/bàn phím điều khiển người 1.

use std::sync::atomic::{AtomicI16, AtomicU16, Ordering};
use std::sync::Mutex;

pub const MAX_PORTS: usize = 4;

// RetroPad
pub const B: u16 = 0;
pub const Y: u16 = 1;
pub const SELECT: u16 = 2;
pub const START: u16 = 3;
pub const UP: u16 = 4;
pub const DOWN: u16 = 5;
pub const LEFT: u16 = 6;
pub const RIGHT: u16 = 7;
pub const A: u16 = 8;
pub const X: u16 = 9;
pub const L: u16 = 10;
pub const R: u16 = 11;
pub const L2: u16 = 12;
pub const R2: u16 = 13;
pub const L3: u16 = 14;
pub const R3: u16 = 15;

#[derive(Default)]
pub struct InputState {
    buttons: [AtomicU16; MAX_PORTS],
    /// Nút do bàn phím / remote (OR vào người 1).
    kb: AtomicU16,
    /// D-pad sinh ra từ cần analog / HAT, theo cổng.
    stick_dpad: [AtomicU16; MAX_PORTS],
    hat_dpad: [AtomicU16; MAX_PORTS],
    analog: [[AtomicI16; 4]; MAX_PORTS],
    devices: Mutex<Vec<i32>>,
}

/// Mã phím Android -> nút RetroPad (bố cục theo vị trí như RetroArch: nút dưới = B, nút phải = A).
pub fn android_key(code: i32) -> Option<u16> {
    Some(match code {
        19 => UP, 20 => DOWN, 21 => LEFT, 22 => RIGHT,
        96 => B, 97 => A, 99 => Y, 100 => X,          // BUTTON_A/B/X/Y
        98 => L2, 101 => R2,                          // BUTTON_C / Z (tay cầm 6 nút)
        102 => L, 103 => R, 104 => L2, 105 => R2, 106 => L3, 107 => R3,
        108 => START, 109 => SELECT,
        23 | 66 => A,                                 // OK trên remote / Enter
        62 => SELECT,                                 // Space
        _ => return None,
    })
}

impl InputState {
    pub fn new() -> Self { Self::default() }

    fn port_for(&self, device: i32) -> usize {
        let mut d = self.devices.lock().unwrap();
        if let Some(i) = d.iter().position(|&x| x == device) {
            return i.min(MAX_PORTS - 1);
        }
        d.push(device);
        (d.len() - 1).min(MAX_PORTS - 1)
    }

    pub fn reset_devices(&self) {
        self.devices.lock().unwrap().clear();
        for p in 0..MAX_PORTS {
            self.buttons[p].store(0, Ordering::Relaxed);
            self.stick_dpad[p].store(0, Ordering::Relaxed);
            self.hat_dpad[p].store(0, Ordering::Relaxed);
        }
        self.kb.store(0, Ordering::Relaxed);
    }

    /// Phím từ Android. gamepad=false: remote/bàn phím -> người 1.
    pub fn android_key_event(&self, device: i32, gamepad: bool, code: i32, down: bool) -> bool {
        let Some(id) = android_key(code) else { return false };
        let bit = 1u16 << id;
        let target = if gamepad { &self.buttons[self.port_for(device)] } else { &self.kb };
        if down { target.fetch_or(bit, Ordering::Relaxed); } else { target.fetch_and(!bit, Ordering::Relaxed); }
        true
    }

    /// Trục analog Android: 0 X, 1 Y, 11 Z, 14 RZ, 15 HAT_X, 16 HAT_Y. value -1..1.
    pub fn android_axis(&self, device: i32, axis: i32, value: f32) {
        let port = self.port_for(device);
        let v = (value.clamp(-1.0, 1.0) * 32767.0) as i16;
        let set_dpad = |reg: &AtomicU16, neg: u16, pos: u16, val: f32| {
            let mut m = reg.load(Ordering::Relaxed) & !((1 << neg) | (1 << pos));
            if val < -0.5 { m |= 1 << neg; }
            if val > 0.5 { m |= 1 << pos; }
            reg.store(m, Ordering::Relaxed);
        };
        match axis {
            0 => { self.analog[port][0].store(v, Ordering::Relaxed); set_dpad(&self.stick_dpad[port], LEFT, RIGHT, value); }
            1 => { self.analog[port][1].store(v, Ordering::Relaxed); set_dpad(&self.stick_dpad[port], UP, DOWN, value); }
            11 => self.analog[port][2].store(v, Ordering::Relaxed),
            14 => self.analog[port][3].store(v, Ordering::Relaxed),
            15 => set_dpad(&self.hat_dpad[port], LEFT, RIGHT, value),
            16 => set_dpad(&self.hat_dpad[port], UP, DOWN, value),
            _ => {}
        }
    }

    /// Đặt thẳng cả bộ nút cho một cổng (giao diện Flutter / máy tính).
    pub fn set_buttons(&self, port: usize, mask: u16) {
        if port < MAX_PORTS { self.buttons[port].store(mask, Ordering::Relaxed); }
    }

    pub fn buttons(&self, port: usize) -> u16 {
        if port >= MAX_PORTS { return 0; }
        let mut m = self.buttons[port].load(Ordering::Relaxed) | self.stick_dpad[port].load(Ordering::Relaxed) | self.hat_dpad[port].load(Ordering::Relaxed);
        if port == 0 { m |= self.kb.load(Ordering::Relaxed); }
        m
    }

    pub fn analog(&self, port: usize, index: usize, id: usize) -> i16 {
        if port >= MAX_PORTS || index > 1 || id > 1 { return 0; }
        self.analog[port][index * 2 + id].load(Ordering::Relaxed)
    }

    /// Nút đang giữ của mọi người chơi (để giao diện kiểm tra tổ hợp mở menu).
    pub fn any_buttons(&self) -> u16 {
        (0..MAX_PORTS).fold(0, |m, p| m | self.buttons(p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ports_by_order() {
        let s = InputState::new();
        s.android_key_event(7, true, 96, true); // tay cầm A -> người 1, nút B
        s.android_key_event(9, true, 97, true); // tay cầm B -> người 2, nút A
        assert_eq!(s.buttons(0), 1 << B);
        assert_eq!(s.buttons(1), 1 << A);
        s.android_axis(9, 0, -0.9);
        assert_eq!(s.buttons(1), (1 << A) | (1 << LEFT));
        s.android_key_event(1, false, 23, true); // OK remote -> người 1
        assert_eq!(s.buttons(0), (1 << B) | (1 << A));
    }
}

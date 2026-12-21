//! Port of `ZunTimer.hpp` (the timer struct; the methods live with `Supervisor`
//! in the original `Supervisor.cpp`).

#![allow(non_snake_case, dead_code)]

use core::ops::Rem;

#[derive(Copy, Clone, Debug, Default)]
pub struct ZunTimer {
    pub previous: i32,
    pub subFrame: f32,
    pub current: i32,
}

impl ZunTimer {
    pub const fn new() -> ZunTimer {
        ZunTimer { previous: 0, subFrame: 0.0, current: 0 }
    }

    /// `ZunTimer::Initialize` (Supervisor.cpp).
    pub fn Initialize(&mut self) {
        self.current = 0;
        self.previous = -1;
        self.subFrame = 0.0;
    }

    /// `ZunTimer::Increment` (Supervisor.cpp).
    pub fn Increment(&mut self, value: i32) {
        if unsafe { crate::Supervisor::g_Supervisor.framerateMultiplier } > 0.99 {
            self.current += value;
        } else if value < 0 {
            self.Decrement(-value);
        } else {
            self.previous = self.current;
            self.subFrame += unsafe { crate::Supervisor::g_Supervisor.gameSpeed } * (value as f32);
            while self.subFrame >= 1.0 {
                self.current += 1;
                self.subFrame -= 1.0;
            }
        }
    }

    /// `ZunTimer::Decrement` (Supervisor.cpp).
    pub fn Decrement(&mut self, value: i32) {
        if unsafe { crate::Supervisor::g_Supervisor.framerateMultiplier } > 0.99 {
            self.current -= value;
        } else if value < 0 {
            self.Increment(-value);
        } else {
            self.previous = self.current;
            self.subFrame -= unsafe { crate::Supervisor::g_Supervisor.gameSpeed } * (value as f32);
            while self.subFrame < 0.0 {
                self.current -= 1;
                self.subFrame += 1.0;
            }
        }
    }

    /// `ZunTimer::SetCurrent` + `operator=(i32)`.
    pub fn SetCurrent(&mut self, value: i32) {
        self.current = value;
        self.subFrame = 0.0;
        self.previous = -999;
    }

    /// `ZunTimer::Tick` (inline in ZunTimer.hpp):
    /// `this->previous = this->current; g_Supervisor.TickTimer(&this->current, &this->subFrame);`
    pub fn Tick(&mut self) -> i32 {
        self.previous = self.current;
        unsafe {
            let sup = &mut *core::ptr::addr_of_mut!(crate::Supervisor::g_Supervisor);
            sup.TickTimer(&mut self.current, &mut self.subFrame);
        }
        self.current
    }
}

// C++ operators: ==, >=, >, <, <= against i32, and % against i32.
impl PartialEq<i32> for ZunTimer {
    #[inline]
    fn eq(&self, time: &i32) -> bool {
        self.current == *time
    }
}
impl PartialOrd<i32> for ZunTimer {
    #[inline]
    fn partial_cmp(&self, time: &i32) -> Option<core::cmp::Ordering> {
        self.current.partial_cmp(time)
    }
}
impl Rem<i32> for ZunTimer {
    type Output = i32;
    #[inline]
    fn rem(self, divisor: i32) -> i32 {
        self.current % divisor
    }
}
impl Rem<i32> for &ZunTimer {
    type Output = i32;
    #[inline]
    fn rem(self, divisor: i32) -> i32 {
        self.current % divisor
    }
}

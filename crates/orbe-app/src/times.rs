//! Tempos de desenho recentes, partilhados com o ultimo `canvas` de cada quadro.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

#[derive(Clone, Default)]
// O instante do primeiro quadro so e lido nas compilacoes com roteiro.
#[cfg_attr(not(any(debug_assertions, feature = "script")), allow(dead_code))]
pub struct FrameTimes(
    Rc<RefCell<VecDeque<f32>>>,
    Rc<std::cell::Cell<f32>>,
    /// Intervalos entre quadros seguidos, para medir a fluidez.
    Rc<RefCell<(Option<std::time::Instant>, VecDeque<f32>)>>,
);

impl FrameTimes {
    pub fn push(&self, ms: f32) {
        #[cfg(any(debug_assertions, feature = "script"))]
        {
            if self.1.get() == 0.0 {
                self.1.set(crate::sys::process_age_ms());
            }
            let mut gaps = self.2.borrow_mut();
            let now = std::time::Instant::now();
            if let Some(last) = gaps.0.replace(now) {
                let gap = now.duration_since(last).as_secs_f32() * 1000.0;
                if gap < 100.0 {
                    if gaps.1.len() >= 2000 {
                        gaps.1.pop_front();
                    }
                    gaps.1.push_back(gap);
                }
            }
        }
        let mut v = self.0.borrow_mut();
        if v.len() >= 2000 {
            v.pop_front();
        }
        v.push_back(ms);
    }

    /// Milissegundos entre o arranque do processo e o primeiro quadro.
    #[cfg(any(debug_assertions, feature = "script"))]
    pub fn first_frame(&self) -> f32 {
        self.1.get()
    }

    #[cfg(any(debug_assertions, feature = "script"))]
    pub fn take(&self) -> Vec<f32> {
        self.0.borrow_mut().drain(..).collect()
    }

    #[cfg(any(debug_assertions, feature = "script"))]
    pub fn take_gaps(&self) -> Vec<f32> {
        self.2.borrow_mut().1.drain(..).collect()
    }
}

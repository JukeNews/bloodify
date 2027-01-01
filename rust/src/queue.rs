use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepeatMode {
    Off,
    All,
    One,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Queue {
    context: Vec<String>,
    order: Vec<usize>,
    position: Option<usize>,
    up_next: Vec<String>,
    shuffle: bool,
    repeat: RepeatMode,
    rng_state: u64,
}

impl Default for Queue {
    fn default() -> Self {
        Self::new(0xB100_D1F4_2026_u64)
    }
}

impl Queue {
    pub fn new(seed: u64) -> Self {
        Self {
            context: Vec::new(),
            order: Vec::new(),
            position: None,
            up_next: Vec::new(),
            shuffle: false,
            repeat: RepeatMode::Off,
            rng_state: if seed == 0 { 1 } else { seed },
        }
    }

    pub fn set_context(&mut self, track_ids: Vec<String>, start_index: usize) {
        self.context = track_ids;
        self.order = (0..self.context.len()).collect();
        if self.context.is_empty() {
            self.position = None;
            return;
        }
        let clamped = start_index.min(self.context.len() - 1);
        if self.shuffle {
            self.shuffle_keeping(clamped);
            self.position = Some(0);
        } else {
            self.position = Some(clamped);
        }
    }

    pub fn current(&self) -> Option<&str> {
        let pos = self.position?;
        let idx = *self.order.get(pos)?;
        self.context.get(idx).map(|s| s.as_str())
    }

    pub fn enqueue(&mut self, track_id: String) {
        self.up_next.push(track_id);
    }

    pub fn up_next(&self) -> &[String] {
        &self.up_next
    }

    pub fn reorder_up_next(&mut self, from: usize, to: usize) -> bool {
        if from >= self.up_next.len() || to >= self.up_next.len() {
            return false;
        }
        let item = self.up_next.remove(from);
        self.up_next.insert(to, item);
        true
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn set_repeat(&mut self, mode: RepeatMode) {
        self.repeat = mode;
    }

    pub fn is_shuffle(&self) -> bool {
        self.shuffle
    }

    pub fn set_shuffle(&mut self, enabled: bool) {
        if self.shuffle == enabled {
            return;
        }
        self.shuffle = enabled;
        if self.context.is_empty() {
            return;
        }
        let current_ctx_idx = self.position.and_then(|p| self.order.get(p).copied());
        if enabled {
            if let Some(cur) = current_ctx_idx {
                self.shuffle_keeping(cur);
                self.position = Some(0);
            } else {
                self.order = (0..self.context.len()).collect();
                self.fisher_yates(0);
            }
        } else {
            self.order = (0..self.context.len()).collect();
            self.position = current_ctx_idx;
        }
    }

    pub fn next(&mut self) -> Option<String> {
        if self.repeat == RepeatMode::One {
            return self.current().map(|s| s.to_string());
        }
        if !self.up_next.is_empty() {
            return Some(self.up_next.remove(0));
        }
        let pos = self.position?;
        if pos + 1 < self.order.len() {
            self.position = Some(pos + 1);
            return self.current().map(|s| s.to_string());
        }
        if self.repeat == RepeatMode::All && !self.order.is_empty() {
            self.position = Some(0);
            return self.current().map(|s| s.to_string());
        }
        None
    }

    pub fn prev(&mut self) -> Option<String> {
        let pos = self.position?;
        if pos > 0 {
            self.position = Some(pos - 1);
            return self.current().map(|s| s.to_string());
        }
        if self.repeat == RepeatMode::All && !self.order.is_empty() {
            self.position = Some(self.order.len() - 1);
            return self.current().map(|s| s.to_string());
        }
        self.current().map(|s| s.to_string())
    }

    fn shuffle_keeping(&mut self, keep_ctx_idx: usize) {
        self.order = (0..self.context.len()).collect();
        if let Some(pos) = self.order.iter().position(|&x| x == keep_ctx_idx) {
            self.order.swap(0, pos);
        }
        if self.order.len() > 2 {
            self.fisher_yates(1);
        }
    }

    fn fisher_yates(&mut self, start: usize) {
        let len = self.order.len();
        for i in (start + 1..len).rev() {
            let span = (i - start + 1) as u64;
            let j = start + (self.next_u64() % span) as usize;
            self.order.swap(i, j);
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng_state = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

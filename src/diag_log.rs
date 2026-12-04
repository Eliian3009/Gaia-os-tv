use std::fmt::Write as _;

pub const DIAG_CAPACITY: usize = 32;
pub const DIAG_MSG_LEN: usize = 112;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum DiagLevel {
    Info = 0,
    Warn = 1,
    Error = 2,
}

#[derive(Clone, Copy)]
pub struct DiagEntry {
    pub seq: u32,
    pub frame: u64,
    pub level: DiagLevel,
    pub len: usize,
    pub buf: [u8; DIAG_MSG_LEN],
}

impl Default for DiagEntry {
    fn default() -> Self {
        Self {
            seq: 0,
            frame: 0,
            level: DiagLevel::Info,
            len: 0,
            buf: [0u8; DIAG_MSG_LEN],
        }
    }
}

impl DiagEntry {
    #[inline]
    pub fn as_str(&self) -> &str {
        let n = self.len.min(DIAG_MSG_LEN);
        core::str::from_utf8(&self.buf[..n]).unwrap_or("<utf8>")
    }
}

/// Écrivain fixe sur pile (`core::fmt::Write`) sans allocation sur le tas
struct FixedBufWriter<'a> {
    buf: &'a mut [u8; DIAG_MSG_LEN],
    pos: usize,
}

impl<'a> FixedBufWriter<'a> {
    #[inline]
    fn new(buf: &'a mut [u8; DIAG_MSG_LEN]) -> Self {
        Self { buf, pos: 0 }
    }
}

impl<'a> core::fmt::Write for FixedBufWriter<'a> {
    #[inline]
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = DIAG_MSG_LEN.saturating_sub(self.pos);
        let take = bytes.len().min(avail);
        if take > 0 {
            self.buf[self.pos..self.pos + take].copy_from_slice(&bytes[..take]);
            self.pos += take;
        }
        Ok(())
    }
}

/// Journal circulaire préalloué (aucune allocation dynamique après création)
pub struct BoundedDiagLog {
    entries: [DiagEntry; DIAG_CAPACITY],
    write_idx: usize,
    count: usize,
    next_seq: u32,
}

impl Default for BoundedDiagLog {
    fn default() -> Self {
        Self::new()
    }
}

impl BoundedDiagLog {
    pub const fn new() -> Self {
        const EMPTY: DiagEntry = DiagEntry {
            seq: 0,
            frame: 0,
            level: DiagLevel::Info,
            len: 0,
            buf: [0u8; DIAG_MSG_LEN],
        };
        Self {
            entries: [EMPTY; DIAG_CAPACITY],
            write_idx: 0,
            count: 0,
            next_seq: 1,
        }
    }

    /// Ajoute une entrée formatée avec zéro allocation sur le tas
    pub fn push_fmt(&mut self, level: DiagLevel, frame: u64, args: core::fmt::Arguments<'_>) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.wrapping_add(1);

        let entry = &mut self.entries[self.write_idx];
        entry.seq = seq;
        entry.frame = frame;
        entry.level = level;
        entry.buf.fill(0);

        let mut writer = FixedBufWriter::new(&mut entry.buf);
        let _ = writer.write_fmt(args);
        entry.len = writer.pos;

        self.write_idx = (self.write_idx + 1) % DIAG_CAPACITY;
        if self.count < DIAG_CAPACITY {
            self.count += 1;
        }

        match level {
            DiagLevel::Info => log::info!("[GAIA-DIAG #{} f={}] {}", seq, frame, entry.as_str()),
            DiagLevel::Warn => log::warn!("[GAIA-DIAG #{} f={}] {}", seq, frame, entry.as_str()),
            DiagLevel::Error => log::error!("[GAIA-DIAG #{} f={}] {}", seq, frame, entry.as_str()),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.count
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// Itère de la plus ancienne à la plus récente entrée stockée (0 allocation)
    pub fn iter_chronological(&self) -> impl Iterator<Item = &DiagEntry> {
        let start = if self.count < DIAG_CAPACITY {
            0
        } else {
            self.write_idx
        };
        let count = self.count;
        (0..count).map(move |offset| {
            let idx = (start + offset) % DIAG_CAPACITY;
            &self.entries[idx]
        })
    }
}

#[macro_export]
macro_rules! diag_info {
    ($log:expr, $frame:expr, $($arg:tt)*) => {
        $log.push_fmt($crate::diag_log::DiagLevel::Info, $frame, format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! diag_warn {
    ($log:expr, $frame:expr, $($arg:tt)*) => {
        $log.push_fmt($crate::diag_log::DiagLevel::Warn, $frame, format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! diag_err {
    ($log:expr, $frame:expr, $($arg:tt)*) => {
        $log.push_fmt($crate::diag_log::DiagLevel::Error, $frame, format_args!($($arg)*))
    };
}

// ─── ANNEAU DE DIAGNOSTIC COMPACT ZÉRO-ALLOCATION SANS ÉCRITURE FLASH ─────────
#[derive(Clone, Copy, Debug, Default)]
pub struct DiagEvent {
    pub code: u16,
    pub value: u32,
}

pub struct DiagRingBuffer<const N: usize> {
    buf: [DiagEvent; N],
    head: usize,
    len: usize,
}

impl<const N: usize> DiagRingBuffer<N> {
    pub const fn new() -> Self {
        Self {
            buf: [DiagEvent { code: 0, value: 0 }; N],
            head: 0,
            len: 0,
        }
    }

    #[inline]
    pub fn push(&mut self, code: u16, value: u32) {
        if N == 0 {
            return;
        }
        self.buf[self.head] = DiagEvent { code, value };
        self.head = (self.head + 1) % N;
        if self.len < N {
            self.len += 1;
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn last_event(&self) -> Option<DiagEvent> {
        if self.len == 0 {
            None
        } else {
            let idx = (self.head + N - 1) % N;
            Some(self.buf[idx])
        }
    }
}

impl<const N: usize> Default for DiagRingBuffer<N> {
    fn default() -> Self {
        Self::new()
    }
}

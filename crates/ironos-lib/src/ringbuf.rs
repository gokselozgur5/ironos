//! Zero-alloc fixed-capacity byte ring buffer for UART and serial I/O.

/// Zero-allocation fixed-capacity byte ring buffer.
///
/// Capacity is `N` bytes.
#[derive(Debug)]
pub struct RingBuffer<const N: usize> {
    buf: [u8; N],
    head: usize,
    tail: usize,
    len: usize,
}

impl<const N: usize> RingBuffer<N> {
    /// Creates an empty ring buffer of capacity `N`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            buf: [0u8; N],
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    /// Returns capacity in bytes.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        N
    }

    /// Returns current number of bytes stored.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if buffer is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Returns `true` if buffer is full.
    #[must_use]
    pub const fn is_full(&self) -> bool {
        self.len == N
    }

    /// Returns the number of free bytes remaining in the buffer.
    #[must_use]
    pub const fn remaining_capacity(&self) -> usize {
        N - self.len
    }

    /// Resets the ring buffer to an empty state without zeroing backing memory.
    pub fn clear(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.len = 0;
    }

    /// Pushes a byte into the ring buffer.
    ///
    /// Returns `Ok(())` on success, or `Err(byte)` if the buffer is full.
    pub fn push(&mut self, byte: u8) -> Result<(), u8> {
        if self.is_full() {
            return Err(byte);
        }
        self.buf[self.tail] = byte;
        self.tail = (self.tail + 1) % N;
        self.len += 1;
        Ok(())
    }

    /// Pops a byte from the front of the ring buffer.
    pub fn pop(&mut self) -> Option<u8> {
        if self.is_empty() {
            return None;
        }
        let byte = self.buf[self.head];
        self.head = (self.head + 1) % N;
        self.len -= 1;
        Some(byte)
    }

    /// Returns the front byte without removing it.
    pub fn peek(&self) -> Option<u8> {
        if self.is_empty() {
            return None;
        }
        Some(self.buf[self.head])
    }

    /// Pushes all bytes from `slice` if enough free capacity remains.
    pub fn try_push_slice(&mut self, slice: &[u8]) -> Result<(), ()> {
        if slice.len() > self.remaining_capacity() {
            return Err(());
        }
        for &byte in slice {
            let _ = self.push(byte);
        }
        Ok(())
    }

    /// Pops up to `dest.len()` bytes into `dest` and returns the count popped.
    pub fn pop_into(&mut self, dest: &mut [u8]) -> usize {
        let mut count = 0;
        for slot in dest.iter_mut() {
            let Some(byte) = self.pop() else {
                break;
            };
            *slot = byte;
            count += 1;
        }
        count
    }
}

impl<const N: usize> Default for RingBuffer<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_push_pop_and_wraparound() {
        let mut ring = RingBuffer::<4>::new();
        assert!(ring.is_empty());
        assert_eq!(ring.capacity(), 4);

        assert!(ring.push(b'A').is_ok());
        assert!(ring.push(b'B').is_ok());
        assert!(ring.push(b'C').is_ok());
        assert!(ring.push(b'D').is_ok());
        assert_eq!(ring.push(b'E'), Err(b'E'));
        assert!(ring.is_full());

        assert_eq!(ring.pop(), Some(b'A'));
        assert_eq!(ring.pop(), Some(b'B'));
        assert!(!ring.is_full());

        // Test wraparound
        assert!(ring.push(b'1').is_ok());
        assert!(ring.push(b'2').is_ok());
        assert!(ring.is_full());

        assert_eq!(ring.pop(), Some(b'C'));
        assert_eq!(ring.pop(), Some(b'D'));
        assert_eq!(ring.pop(), Some(b'1'));
        assert_eq!(ring.pop(), Some(b'2'));
        assert_eq!(ring.pop(), None);
        assert!(ring.is_empty());
    }

    #[test]
    fn test_clear_default_and_remaining_capacity() {
        let mut ring = RingBuffer::<3>::default();
        assert_eq!(ring.remaining_capacity(), 3);
        assert!(ring.push(b'x').is_ok());
        assert_eq!(ring.remaining_capacity(), 2);
        assert!(ring.push(b'y').is_ok());
        assert_eq!(ring.len(), 2);
        assert_eq!(ring.remaining_capacity(), 1);

        ring.clear();
        assert!(ring.is_empty());
        assert_eq!(ring.len(), 0);
        assert_eq!(ring.remaining_capacity(), 3);
        assert_eq!(ring.pop(), None);
        assert!(ring.push(b'z').is_ok());
        assert_eq!(ring.pop(), Some(b'z'));
    }

    #[test]
    fn test_single_byte_capacity_and_repeated_wraparound() {
        let mut ring = RingBuffer::<1>::new();
        for byte in b'a'..=b'f' {
            assert!(ring.is_empty());
            assert!(ring.push(byte).is_ok());
            assert!(ring.is_full());
            assert_eq!(ring.push(b'!'), Err(b'!'));
            assert_eq!(ring.pop(), Some(byte));
        }
        assert!(ring.is_empty());
    }

    #[test]
    fn test_peek_empty_and_populated() {
        let mut ring = RingBuffer::<2>::new();
        assert_eq!(ring.peek(), None);
        assert!(ring.push(b'x').is_ok());
        assert_eq!(ring.peek(), Some(b'x'));
        assert_eq!(ring.len(), 1);
        assert_eq!(ring.pop(), Some(b'x'));
        assert_eq!(ring.peek(), None);
    }

    #[test]
    fn test_peek_across_wraparound() {
        let mut ring = RingBuffer::<2>::new();
        assert!(ring.push(b'a').is_ok());
        assert!(ring.push(b'b').is_ok());
        assert_eq!(ring.pop(), Some(b'a'));
        assert!(ring.push(b'c').is_ok());
        assert_eq!(ring.peek(), Some(b'b'));
        assert_eq!(ring.pop(), Some(b'b'));
        assert_eq!(ring.peek(), Some(b'c'));
    }

    #[test]
    fn test_clear_after_wraparound() {
        let mut ring = RingBuffer::<2>::new();
        assert!(ring.push(b'1').is_ok());
        assert_eq!(ring.pop(), Some(b'1'));
        assert!(ring.push(b'2').is_ok());
        assert!(ring.push(b'3').is_ok());
        ring.clear();
        assert!(ring.is_empty());
        assert_eq!(ring.peek(), None);
        assert!(ring.push(b'4').is_ok());
        assert_eq!(ring.pop(), Some(b'4'));
    }

    #[test]
    fn test_full_capacity_rejection_on_push() {
        let mut ring = RingBuffer::<2>::new();
        assert!(ring.push(b'a').is_ok());
        assert!(ring.push(b'b').is_ok());
        assert!(ring.is_full());
        assert!(ring.push(b'c').is_err());
    }

    #[test]
    fn test_multiple_wraparound_cycles_preserve_order() {
        let mut ring = RingBuffer::<3>::new();
        for round in 0u8..5 {
            assert!(ring.push(b'a' + round).is_ok());
            assert!(ring.push(b'b' + round).is_ok());
            assert_eq!(ring.pop(), Some(b'a' + round));
            assert_eq!(ring.pop(), Some(b'b' + round));
            assert!(ring.is_empty());
        }
    }

    #[test]
    fn test_is_full_and_len_invariants_during_drain() {
        let mut ring = RingBuffer::<2>::new();
        assert!(ring.push(b'x').is_ok());
        assert!(ring.push(b'y').is_ok());
        assert!(ring.is_full());
        assert_eq!(ring.len(), 2);
        assert_eq!(ring.pop(), Some(b'x'));
        assert!(!ring.is_full());
        assert_eq!(ring.len(), 1);
    }

    #[test]
    fn test_pop_on_empty_buffer_returns_none() {
        let mut ring = RingBuffer::<2>::new();
        assert_eq!(ring.pop(), None);
        assert!(ring.is_empty());
        assert!(!ring.is_full());
    }

    #[test]
    fn test_try_push_slice_wraparound_and_overflow() {
        let mut ring = RingBuffer::<4>::new();
        assert!(ring.try_push_slice(b"ab").is_ok());
        assert_eq!(ring.pop(), Some(b'a'));
        assert!(ring.try_push_slice(b"cde").is_ok());
        assert!(ring.try_push_slice(b"f").is_err());
        assert_eq!(ring.len(), 4);
    }

    #[test]
    fn test_pop_into_partial_and_full_drain() {
        let mut ring = RingBuffer::<5>::new();
        assert!(ring.try_push_slice(b"hello").is_ok());

        let mut head = [0u8; 2];
        assert_eq!(ring.pop_into(&mut head), 2);
        assert_eq!(&head, b"he");

        let mut tail = [0u8; 4];
        assert_eq!(ring.pop_into(&mut tail), 3);
        assert_eq!(&tail[..3], b"llo");
        assert!(ring.is_empty());
    }
}

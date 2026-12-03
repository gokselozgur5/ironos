//! Core support library for ironos bare-metal kernel.

#![no_std]
#![warn(missing_docs)]

pub mod allocator;
pub mod ramfs;
pub mod ringbuf;
pub mod sched;
pub mod shell;
pub mod sv39;

#[cfg(test)]
mod tests {
    use crate::allocator::FrameAllocator;
    use crate::ramfs::RamFs;
    use crate::ringbuf::RingBuffer;
    use crate::sched::Scheduler;
    use crate::shell::{parse_command, Command, LineBuffer};
    use crate::sv39::PageTableEntry;

    #[test]
    fn test_ringbuf_to_linebuffer_integration() {
        let mut ring = RingBuffer::<16>::new();
        for &b in b"help\n" {
            ring.push(b).unwrap();
        }
        let mut lb = LineBuffer::<16>::new();
        let mut submitted = None;
        while let Some(b) = ring.pop() {
            if let Some(line) = lb.push(b) {
                submitted = Some(parse_command(line));
            }
        }
        assert_eq!(submitted, Some(Command::Help));
    }

    #[test]
    fn test_allocator_and_sv39_pte_mapping() {
        let mut alloc = FrameAllocator::<1>::new(0x8000_0000);
        let paddr = alloc.alloc_frame().expect("frame");
        let pte = PageTableEntry::new(paddr, PageTableEntry::V | PageTableEntry::R | PageTableEntry::W);
        assert!(pte.is_valid());
        assert!(pte.is_leaf());
        assert_eq!(pte.paddr(), paddr);
        assert!(alloc.free_frame(paddr));
    }
}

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
        while let Some(b) = ring.pop() {
            if let Some(line) = lb.push(b) {
                assert_eq!(parse_command(line), Command::Help);
                return;
            }
        }
        panic!("expected submitted command");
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

    #[test]
    fn test_scheduler_and_ramfs_workflow() {
        let mut sched = Scheduler::<2>::new();
        let mut fs = RamFs::<2, 16>::new();
        let tid = sched.spawn("logger").unwrap();
        assert_eq!(sched.schedule_next(), Some(tid));
        fs.create_or_write("status", b"running").unwrap();
        assert_eq!(fs.read("status"), Some(&b"running"[..]));
    }

    #[test]
    fn test_shell_command_dispatch_with_ramfs() {
        let mut fs = RamFs::<2, 16>::new();
        if let Command::Write(name, body) = parse_command("write motd hello") {
            fs.create_or_write(name, body.as_bytes()).unwrap();
        }
        assert_eq!(fs.read("motd"), Some(&b"hello"[..]));
    }

    #[test]
    fn test_allocator_frame_alignment_with_sv39() {
        let mut alloc = FrameAllocator::<1>::new(0x8000_0000);
        let frame = alloc.alloc_frame().expect("frame");
        assert!(crate::sv39::is_page_aligned(frame));
        assert_eq!(crate::sv39::align_down(frame + 123), frame);
    }
}

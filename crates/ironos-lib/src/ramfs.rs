//! In-memory fixed-capacity zero-alloc RAM filesystem.

/// Maximum length of a filename in bytes.
pub const MAX_NAME_LEN: usize = 24;

/// A single file stored in the in-memory RAM filesystem.
#[derive(Clone, Copy)]
pub struct RamFile<const MAX_DATA: usize> {
    name: [u8; MAX_NAME_LEN],
    name_len: usize,
    data: [u8; MAX_DATA],
    data_len: usize,
    used: bool,
}

impl<const MAX_DATA: usize> RamFile<MAX_DATA> {
    /// Creates an empty unused file slot.
    #[must_use]
    pub const fn empty() -> Self {
        Self {
            name: [0u8; MAX_NAME_LEN],
            name_len: 0,
            data: [0u8; MAX_DATA],
            data_len: 0,
            used: false,
        }
    }

    /// Returns the file name as a byte slice.
    #[must_use]
    pub fn name_bytes(&self) -> &[u8] {
        &self.name[..self.name_len]
    }

    /// Returns the file name as a string slice if valid UTF-8.
    #[must_use]
    pub fn name_str(&self) -> &str {
        core::str::from_utf8(self.name_bytes()).unwrap_or("")
    }

    /// Returns the file contents.
    #[must_use]
    pub fn data(&self) -> &[u8] {
        &self.data[..self.data_len]
    }
}

/// In-memory fixed-capacity zero-alloc RAM filesystem.
pub struct RamFs<const MAX_FILES: usize, const MAX_DATA: usize> {
    files: [RamFile<MAX_DATA>; MAX_FILES],
    count: usize,
}

impl<const MAX_FILES: usize, const MAX_DATA: usize> RamFs<MAX_FILES, MAX_DATA> {
    /// Creates an empty RAM filesystem instance.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            files: [RamFile::empty(); MAX_FILES],
            count: 0,
        }
    }

    /// Finds a file slot index by name if present.
    #[must_use]
    pub fn find_index(&self, name: &str) -> Option<usize> {
        let name_bytes = name.as_bytes();
        for (i, file) in self.files.iter().enumerate() {
            if file.used && file.name_bytes() == name_bytes {
                return Some(i);
            }
        }
        None
    }

    /// Reads file data by name if the file exists.
    #[must_use]
    pub fn read(&self, name: &str) -> Option<&[u8]> {
        let idx = self.find_index(name)?;
        Some(self.files[idx].data())
    }

    /// Returns `true` if a file with `name` exists.
    #[must_use]
    pub fn exists(&self, name: &str) -> bool {
        self.find_index(name).is_some()
    }

    /// Deletes a file by name, returning `true` if it existed.
    pub fn delete(&mut self, name: &str) -> bool {
        let Some(idx) = self.find_index(name) else {
            return false;
        };
        self.files[idx] = RamFile::empty();
        self.count -= 1;
        true
    }

    /// Creates a file or updates its content if it already exists.
    pub fn create_or_write(&mut self, name: &str, data: &[u8]) -> Result<(), &'static str> {
        let name_bytes = name.as_bytes();
        if name_bytes.is_empty() || name_bytes.len() > MAX_NAME_LEN {
            return Err("invalid filename length");
        }
        if data.len() > MAX_DATA {
            return Err("file data exceeds maximum size");
        }

        if let Some(idx) = self.find_index(name) {
            let slot = &mut self.files[idx];
            slot.data[..data.len()].copy_from_slice(data);
            slot.data_len = data.len();
            return Ok(());
        }

        for slot in &mut self.files {
            if !slot.used {
                slot.name[..name_bytes.len()].copy_from_slice(name_bytes);
                slot.name_len = name_bytes.len();
                slot.data[..data.len()].copy_from_slice(data);
                slot.data_len = data.len();
                slot.used = true;
                self.count += 1;
                return Ok(());
            }
        }
        Err("ramfs file limit reached")
    }

    /// Returns the number of stored files.
    #[must_use]
    pub const fn file_count(&self) -> usize {
        self.count
    }

    /// Returns the total bytes occupied across all stored files.
    #[must_use]
    pub fn used_bytes(&self) -> usize {
        let mut total = 0;
        for file in &self.files {
            if file.used {
                total += file.data_len;
            }
        }
        total
    }

    /// Returns an iterator over all active files in the filesystem.
    pub fn files(&self) -> impl Iterator<Item = &RamFile<MAX_DATA>> {
        self.files.iter().filter(|f| f.used)
    }

    /// Returns the size in bytes of the named file, if it exists.
    pub fn file_size(&self, name: &str) -> Option<usize> {
        self.read(name).map(|data| data.len())
    }

    /// Removes all files from the filesystem.
    pub fn clear(&mut self) {
        for file in &mut self.files {
            file.used = false;
            file.name_len = 0;
            file.data_len = 0;
        }
        self.count = 0;
    }

    /// Renames an existing file from `old_name` to `new_name`.
    pub fn rename(&mut self, old_name: &str, new_name: &str) -> Result<(), &'static str> {
        let new_bytes = new_name.as_bytes();
        if new_bytes.is_empty() || new_bytes.len() > MAX_NAME_LEN {
            return Err("invalid filename length");
        }
        if self.exists(new_name) {
            return Err("target file already exists");
        }
        let slot = self
            .files
            .iter_mut()
            .find(|f| f.used && f.name_str() == old_name)
            .ok_or("source file not found")?;
        slot.name[..new_bytes.len()].copy_from_slice(new_bytes);
        slot.name_len = new_bytes.len();
        Ok(())
    }
}

impl<const MAX_FILES: usize, const MAX_DATA: usize> Default for RamFs<MAX_FILES, MAX_DATA> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ramfs_create_read_overwrite() {
        let mut fs = RamFs::<4, 64>::new();
        assert_eq!(fs.file_count(), 0);
        assert_eq!(fs.used_bytes(), 0);

        fs.create_or_write("motd", b"ironos ready").unwrap();
        assert_eq!(fs.file_count(), 1);
        assert_eq!(fs.used_bytes(), 12);
        assert_eq!(fs.read("motd"), Some(&b"ironos ready"[..]));

        fs.create_or_write("motd", b"updated").unwrap();
        assert_eq!(fs.file_count(), 1);
        assert_eq!(fs.used_bytes(), 7);
        assert_eq!(fs.read("motd"), Some(&b"updated"[..]));
    }

    #[test]
    fn test_ramfs_limits_and_listing() {
        let mut fs = RamFs::<2, 16>::new();
        fs.create_or_write("f1", b"data1").unwrap();
        fs.create_or_write("f2", b"data2").unwrap();
        assert!(fs.create_or_write("f3", b"data3").is_err());
        assert_eq!(fs.file_count(), 2);
        assert!(fs.read("none").is_none());

        let mut count = 0;
        for file in fs.files() {
            count += 1;
            assert!(file.name_str() == "f1" || file.name_str() == "f2");
        }
        assert_eq!(count, 2);
    }

    #[test]
    fn test_ramfs_delete_exists_and_slot_reuse() {
        let mut fs = RamFs::<2, 16>::default();
        fs.create_or_write("a", b"123").unwrap();
        fs.create_or_write("b", b"4567").unwrap();
        assert!(fs.exists("a"));
        assert!(!fs.exists("missing"));

        assert!(fs.delete("a"));
        assert!(!fs.delete("a"));
        assert!(!fs.exists("a"));
        assert_eq!(fs.file_count(), 1);
        assert_eq!(fs.used_bytes(), 4);

        fs.create_or_write("c", b"89").unwrap();
        assert_eq!(fs.file_count(), 2);
        assert_eq!(fs.used_bytes(), 6);
        assert_eq!(fs.read("c"), Some(&b"89"[..]));
    }

    #[test]
    fn test_ramfs_validation_errors() {
        let mut fs = RamFs::<2, 4>::new();
        assert!(fs.create_or_write("", b"a").is_err());
        let long_name = "a".repeat(MAX_NAME_LEN + 1);
        assert!(fs.create_or_write(&long_name, b"a").is_err());
        assert!(fs.create_or_write("ok", b"12345").is_err());
        assert_eq!(fs.file_count(), 0);
        assert!(fs.create_or_write("empty", b"").is_ok());
        assert_eq!(fs.read("empty"), Some(&b""[..]));
    }

    #[test]
    fn test_file_size_present_and_missing() {
        let mut fs = RamFs::<2, 8>::new();
        assert_eq!(fs.file_size("missing"), None);
        fs.create_or_write("doc", b"hello").unwrap();
        assert_eq!(fs.file_size("doc"), Some(5));
        assert!(fs.delete("doc"));
        assert_eq!(fs.file_size("doc"), None);
    }

    #[test]
    fn test_max_filename_and_exact_capacity() {
        let mut fs = RamFs::<1, 4>::new();
        let max_name = "x".repeat(MAX_NAME_LEN);
        assert!(fs.create_or_write(&max_name, b"1234").is_ok());
        assert_eq!(fs.file_size(&max_name), Some(4));
        assert_eq!(fs.used_bytes(), 4);
    }

    #[test]
    fn test_overwrite_truncation_and_growth() {
        let mut fs = RamFs::<2, 8>::new();
        fs.create_or_write("log", b"abcdef").unwrap();
        assert_eq!(fs.file_size("log"), Some(6));
        fs.create_or_write("log", b"xy").unwrap();
        assert_eq!(fs.read("log"), Some(&b"xy"[..]));
        assert_eq!(fs.used_bytes(), 2);
        fs.create_or_write("log", b"12345678").unwrap();
        assert_eq!(fs.file_size("log"), Some(8));
    }

    #[test]
    fn test_empty_file_creation_and_read() {
        let mut fs = RamFs::<2, 8>::new();
        assert!(fs.create_or_write("empty", b"").is_ok());
        assert_eq!(fs.file_size("empty"), Some(0));
        assert_eq!(fs.read("empty"), Some(&b""[..]));
        assert_eq!(fs.used_bytes(), 0);
    }

    #[test]
    fn test_delete_and_recreate_frees_slot() {
        let mut fs = RamFs::<1, 4>::new();
        fs.create_or_write("a", b"12").unwrap();
        assert!(fs.delete("a"));
        assert_eq!(fs.files().count(), 0);
        assert!(fs.create_or_write("b", b"3456").is_ok());
        assert_eq!(fs.read("b"), Some(&b"3456"[..]));
    }

    #[test]
    fn test_delete_missing_file_returns_false() {
        let mut fs = RamFs::<2, 8>::new();
        assert!(!fs.delete("ghost"));
        assert_eq!(fs.read("ghost"), None);
    }

    #[test]
    fn test_used_bytes_tracks_multiple_files() {
        let mut fs = RamFs::<3, 16>::new();
        fs.create_or_write("f1", b"123").unwrap();
        fs.create_or_write("f2", b"4567").unwrap();
        assert_eq!(fs.files().count(), 2);
        assert_eq!(fs.used_bytes(), 7);
        assert!(fs.delete("f1"));
        assert_eq!(fs.used_bytes(), 4);
    }

    #[test]
    fn test_clear_resets_file_count_and_used_bytes() {
        let mut fs = RamFs::<2, 8>::new();
        fs.create_or_write("a", b"12").unwrap();
        fs.create_or_write("b", b"345").unwrap();
        fs.clear();
        assert_eq!(fs.file_count(), 0);
        assert_eq!(fs.used_bytes(), 0);
        assert!(!fs.exists("a"));
    }

    #[test]
    fn test_rename_success_and_error_cases() {
        let mut fs = RamFs::<2, 8>::new();
        fs.create_or_write("old", b"data").unwrap();
        assert!(fs.rename("old", "new").is_ok());
        assert_eq!(fs.read("new"), Some(b"data".as_slice()));
        assert!(!fs.exists("old"));
        assert!(fs.rename("missing", "x").is_err());
        assert!(fs.rename("new", "").is_err());
    }
}

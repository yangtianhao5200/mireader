//! Fixed-capacity application data types shared by UI and core logic.

#[derive(Copy, Clone)]
pub struct FixedStr<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> FixedStr<N> {
    pub const fn new() -> Self {
        Self { bytes: [0; N], len: 0 }
    }
    pub fn clear(&mut self) {
        self.len = 0;
        self.bytes[0] = 0;
    }
    pub fn set(&mut self, text: &str) {
        let n = text.len().min(N.saturating_sub(1));
        self.bytes[..n].copy_from_slice(&text.as_bytes()[..n]);
        self.len = n;
        self.bytes[n] = 0;
    }
    pub fn push_str(&mut self, text: &str) {
        let room = N.saturating_sub(1).saturating_sub(self.len);
        let n = text.len().min(room);
        self.bytes[self.len..self.len + n].copy_from_slice(&text.as_bytes()[..n]);
        self.len += n;
        self.bytes[self.len] = 0;
    }
    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl<const N: usize> Default for FixedStr<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Copy, Clone, Default)]
pub struct Entry {
    pub name: FixedStr<64>,
    pub is_dir: bool,
}

impl Entry {
    pub const EMPTY: Entry = Entry {
        name: FixedStr::new(),
        is_dir: false,
    };
}

pub fn sort_entries(entries: &mut [Entry]) {
    for i in 0..entries.len() {
        let mut j = i;
        while j > 0 {
            let swap = (entries[j - 1].is_dir < entries[j].is_dir)
                || (entries[j - 1].is_dir == entries[j].is_dir
                    && entries[j - 1].name.as_str() > entries[j].name.as_str());
            if !swap {
                break;
            }
            entries.swap(j - 1, j);
            j -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_sort_before_files_and_names_ascending() {
        let mut list = [
            Entry { name: { let mut s = FixedStr::new(); s.set("b.txt"); s }, is_dir: false },
            Entry { name: { let mut s = FixedStr::new(); s.set("B目录"); s }, is_dir: true },
            Entry { name: { let mut s = FixedStr::new(); s.set("a.txt"); s }, is_dir: false },
            Entry { name: { let mut s = FixedStr::new(); s.set("A目录"); s }, is_dir: true },
        ];
        sort_entries(&mut list);
        let names: [&str; 4] = [list[0].name.as_str(), list[1].name.as_str(), list[2].name.as_str(), list[3].name.as_str()];
        assert_eq!(names, ["A目录", "B目录", "a.txt", "b.txt"]);
    }
}

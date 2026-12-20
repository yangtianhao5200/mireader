//! Fixed-capacity application data types shared by UI and core logic.

/// Copy a valid UTF-8 prefix, reserving a byte for the C terminator.
pub fn copy_cstr(src: &str, dst: &mut [u8]) -> usize {
    if dst.is_empty() {
        return 0;
    }
    let mut n = src.len().min(dst.len() - 1);
    while n > 0 && !src.is_char_boundary(n) {
        n -= 1;
    }
    dst[..n].copy_from_slice(&src.as_bytes()[..n]);
    dst[n] = 0;
    n
}

#[derive(Copy, Clone)]
pub struct FixedStr<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> FixedStr<N> {
    pub const fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }
    pub fn clear(&mut self) {
        self.len = 0;
        if N > 0 {
            self.bytes[0] = 0;
        }
    }
    pub fn set(&mut self, text: &str) {
        self.len = copy_cstr(text, &mut self.bytes);
    }
    pub fn push_str(&mut self, text: &str) {
        self.len += copy_cstr(text, &mut self.bytes[self.len..]);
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
            let swap = (!entries[j - 1].is_dir && entries[j].is_dir)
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
            Entry {
                name: {
                    let mut s = FixedStr::new();
                    s.set("b.txt");
                    s
                },
                is_dir: false,
            },
            Entry {
                name: {
                    let mut s = FixedStr::new();
                    s.set("B目录");
                    s
                },
                is_dir: true,
            },
            Entry {
                name: {
                    let mut s = FixedStr::new();
                    s.set("a.txt");
                    s
                },
                is_dir: false,
            },
            Entry {
                name: {
                    let mut s = FixedStr::new();
                    s.set("A目录");
                    s
                },
                is_dir: true,
            },
        ];
        sort_entries(&mut list);
        let names: [&str; 4] = [
            list[0].name.as_str(),
            list[1].name.as_str(),
            list[2].name.as_str(),
            list[3].name.as_str(),
        ];
        assert_eq!(names, ["A目录", "B目录", "a.txt", "b.txt"]);
    }

    #[test]
    fn c_strings_respect_every_utf8_boundary_and_terminate() {
        for input in ["", "ASCII", "阅读器", "a中🙂é文z"] {
            for capacity in 0..32 {
                let mut out = [0x55; 32];
                let n = copy_cstr(input, &mut out[..capacity]);
                assert!(input.is_char_boundary(n));
                assert_eq!(&out[..n], &input.as_bytes()[..n]);
                if capacity > 0 {
                    assert!(n < capacity);
                    assert_eq!(out[n], 0);
                }
                assert!(out[capacity..].iter().all(|&byte| byte == 0x55));
            }
        }
        let mut empty = FixedStr::<0>::new();
        empty.set("阅读");
        empty.push_str("🙂");
        empty.clear();
        assert_eq!(empty.as_str(), "");
        let mut one = FixedStr::<1>::new();
        one.set("a");
        assert_eq!(one.as_str(), "");
    }

    #[test]
    fn fixed_strings_truncate_at_utf8_boundaries() {
        let mut value = FixedStr::<5>::new();
        value.set("阅读器");
        assert_eq!(value.as_str(), "阅");
        value.push_str("书库");
        assert_eq!(value.as_str(), "阅");

        let mut value = FixedStr::<8>::new();
        value.set("阅读");
        value.push_str("器");
        assert_eq!(value.as_str(), "阅读");
    }
}

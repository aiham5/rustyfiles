//! Stand-ins for `std::os::windows` extension traits, so code written against them builds on Linux.
//! Windows-only knobs (creation flags, share modes, attributes) are accepted and ignored; the times
//! and sizes are read from the ordinary metadata and given back in Windows' units (FILETIME: 100 ns since 1601).

pub mod process {
    pub trait CommandExt {
        fn creation_flags(&mut self, _flags: u32) -> &mut Self;
        fn raw_arg<S: AsRef<std::ffi::OsStr>>(&mut self, arg: S) -> &mut Self;
    }
    impl CommandExt for std::process::Command {
        fn creation_flags(&mut self, _flags: u32) -> &mut Self {
            self
        }
        fn raw_arg<S: AsRef<std::ffi::OsStr>>(&mut self, arg: S) -> &mut Self {
            self.arg(arg)
        }
    }
}

pub mod fs {
    pub trait OpenOptionsExt {
        fn access_mode(&mut self, _access: u32) -> &mut Self;
        fn share_mode(&mut self, _val: u32) -> &mut Self;
        fn custom_flags(&mut self, _flags: u32) -> &mut Self;
        fn attributes(&mut self, _val: u32) -> &mut Self;
    }
    impl OpenOptionsExt for std::fs::OpenOptions {
        fn access_mode(&mut self, _access: u32) -> &mut Self {
            self
        }
        fn share_mode(&mut self, _val: u32) -> &mut Self {
            self
        }
        fn custom_flags(&mut self, _flags: u32) -> &mut Self {
            self
        }
        fn attributes(&mut self, _val: u32) -> &mut Self {
            self
        }
    }

    /// FILETIME of a system time (100 ns ticks since 1601-01-01).
    fn filetime(t: std::io::Result<std::time::SystemTime>) -> u64 {
        const EPOCH_DIFF_SECS: u64 = 11_644_473_600;
        t.ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| (d.as_secs() + EPOCH_DIFF_SECS) * 10_000_000 + u64::from(d.subsec_nanos() / 100))
            .unwrap_or(0)
    }

    pub trait MetadataExt {
        fn file_attributes(&self) -> u32;
        fn creation_time(&self) -> u64;
        fn last_access_time(&self) -> u64;
        fn last_write_time(&self) -> u64;
        fn file_size(&self) -> u64;
    }
    impl MetadataExt for std::fs::Metadata {
        fn file_attributes(&self) -> u32 {
            // FILE_ATTRIBUTE_DIRECTORY / READONLY / NORMAL, the ones that mean something here.
            let mut a = 0;
            if self.is_dir() {
                a |= 0x10;
            }
            if self.permissions().readonly() {
                a |= 0x1;
            }
            if a == 0 { 0x80 } else { a }
        }
        fn creation_time(&self) -> u64 {
            filetime(self.created().or_else(|_| self.modified()))
        }
        fn last_access_time(&self) -> u64 {
            filetime(self.accessed())
        }
        fn last_write_time(&self) -> u64 {
            filetime(self.modified())
        }
        fn file_size(&self) -> u64 {
            self.len()
        }
    }
}

pub mod ffi {
    use std::ffi::{OsStr, OsString};

    pub trait OsStrExt {
        fn encode_wide(&self) -> std::vec::IntoIter<u16>;
    }
    impl OsStrExt for OsStr {
        fn encode_wide(&self) -> std::vec::IntoIter<u16> {
            self.to_string_lossy().encode_utf16().collect::<Vec<_>>().into_iter()
        }
    }

    pub trait OsStringExt {
        fn from_wide(wide: &[u16]) -> Self;
    }
    impl OsStringExt for OsString {
        fn from_wide(wide: &[u16]) -> Self {
            OsString::from(String::from_utf16_lossy(wide))
        }
    }
}

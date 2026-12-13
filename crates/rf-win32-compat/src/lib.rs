//! On Linux the app is built with this crate in place of the `windows` crate (see rf-app's Cargo.toml), so the scattered one-line
//! Win32 queries it makes for input state and window geometry still build. Each answers as "nothing special is happening":
//! no key held, the cursor at the origin, no foreground window, the default double-click time. Anything that would change state
//! is a no-op. Real Linux answers belong in rf-linux; these only keep Windows code unchanged where a neutral answer is harmless.
#![allow(non_snake_case, non_camel_case_types, clippy::missing_safety_doc)]

pub mod core {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Error;
    impl std::fmt::Display for Error {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("not available on this platform")
        }
    }
    impl std::error::Error for Error {}
    pub type Result<T> = std::result::Result<T, Error>;
}

pub mod Win32 {
    pub mod Foundation {
        #[repr(transparent)]
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub struct HWND(pub *mut core::ffi::c_void);
        impl Default for HWND {
            fn default() -> Self {
                HWND(core::ptr::null_mut())
            }
        }
        impl HWND {
            pub fn is_invalid(&self) -> bool {
                self.0.is_null()
            }
        }

        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct BOOL(pub i32);
        impl BOOL {
            pub fn as_bool(self) -> bool {
                self.0 != 0
            }
        }

        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct POINT {
            pub x: i32,
            pub y: i32,
        }

        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct RECT {
            pub left: i32,
            pub top: i32,
            pub right: i32,
            pub bottom: i32,
        }
    }

    pub mod UI {
        pub mod Input {
            pub mod KeyboardAndMouse {
                use crate::core::Result;

                #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
                pub struct VIRTUAL_KEY(pub u16);
                pub const VK_LBUTTON: VIRTUAL_KEY = VIRTUAL_KEY(0x01);
                pub const VK_RBUTTON: VIRTUAL_KEY = VIRTUAL_KEY(0x02);
                pub const VK_SHIFT: VIRTUAL_KEY = VIRTUAL_KEY(0x10);
                pub const VK_CONTROL: VIRTUAL_KEY = VIRTUAL_KEY(0x11);
                pub const VK_MENU: VIRTUAL_KEY = VIRTUAL_KEY(0x12);

                /// No key is reported held.
                pub unsafe fn GetKeyState(_vk: i32) -> i16 {
                    0
                }
                pub unsafe fn GetAsyncKeyState(_vk: i32) -> i16 {
                    0
                }
                pub unsafe fn ReleaseCapture() -> Result<()> {
                    Ok(())
                }
                /// The usual default (500 ms).
                pub unsafe fn GetDoubleClickTime() -> u32 {
                    500
                }
            }
        }

        pub mod WindowsAndMessaging {
            use crate::Win32::Foundation::{BOOL, HWND, POINT, RECT};
            use crate::core::{Error, Result};

            /// The cursor position is not known here (Wayland does not tell it): an error, which callers treat as "unknown".
            pub unsafe fn GetCursorPos(_p: *mut POINT) -> Result<()> {
                Err(Error)
            }
            pub unsafe fn GetForegroundWindow() -> HWND {
                HWND::default()
            }
            pub unsafe fn GetWindowRect(_hwnd: HWND, _r: *mut RECT) -> Result<()> {
                Err(Error)
            }
            pub unsafe fn GetClientRect(_hwnd: HWND, _r: *mut RECT) -> Result<()> {
                Err(Error)
            }
            /// Window handles are not checked off Windows: taken as live.
            pub unsafe fn IsWindow(hwnd: Option<HWND>) -> BOOL {
                BOOL(hwnd.is_some() as i32)
            }
            pub unsafe fn GetWindowThreadProcessId(_hwnd: HWND, _pid: Option<*mut u32>) -> u32 {
                0
            }
        }
    }

    pub mod System {
        pub mod Threading {
            pub unsafe fn GetCurrentThreadId() -> u32 {
                0
            }
            pub unsafe fn GetCurrentProcessId() -> u32 {
                std::process::id()
            }
        }
    }
}

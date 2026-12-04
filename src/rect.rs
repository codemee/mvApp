//! 與平台無關的矩形（left/top/right/bottom，螢幕座標；Windows 為像素、macOS 為 point）。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rc {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rc {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

#[cfg(windows)]
impl From<windows::Win32::Foundation::RECT> for Rc {
    fn from(r: windows::Win32::Foundation::RECT) -> Self {
        Rc { left: r.left, top: r.top, right: r.right, bottom: r.bottom }
    }
}

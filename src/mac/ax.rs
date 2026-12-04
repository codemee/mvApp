//! 輔助使用（Accessibility）API 的精簡封裝。

use std::ffi::c_void;

use core_foundation::array::CFArray;
use core_foundation::base::{CFType, CFTypeRef, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::{CFString, CFStringRef};

type AXError = i32;
const AX_OK: AXError = 0;
const AX_VALUE_CGPOINT: u32 = 1;
const AX_VALUE_CGSIZE: u32 = 2;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
    fn AXUIElementCopyAttributeValue(el: CFTypeRef, attr: CFStringRef, value: *mut CFTypeRef) -> AXError;
    fn AXUIElementSetAttributeValue(el: CFTypeRef, attr: CFStringRef, value: CFTypeRef) -> AXError;
    fn AXUIElementPerformAction(el: CFTypeRef, action: CFStringRef) -> AXError;
    fn AXUIElementSetMessagingTimeout(el: CFTypeRef, seconds: f32) -> AXError;
    fn AXValueCreate(kind: u32, ptr: *const c_void) -> CFTypeRef;
    fn AXValueGetValue(value: CFTypeRef, kind: u32, ptr: *mut c_void) -> bool;
    /// 私有但長年穩定的函式（yabai、Rectangle 等都在用）：由 AX 視窗取得 CGWindowID。
    fn _AXUIElementGetWindow(el: CFTypeRef, id: *mut u32) -> AXError;
}

/// 是否已取得「輔助使用」授權。
pub fn trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

/// 同 [`trusted`]；尚未授權時請系統跳出授權提示（引導使用者到系統設定）。
pub fn trusted_prompt() -> bool {
    let key = CFString::new("AXTrustedCheckOptionPrompt");
    let dict = CFDictionary::from_CFType_pairs(&[(key.as_CFType(), CFBoolean::true_value().as_CFType())]);
    unsafe { AXIsProcessTrustedWithOptions(dict.as_concrete_TypeRef() as *const c_void) }
}

/// 一個 AX 元素（應用程式或視窗）。
pub struct Element(CFType);

impl Element {
    pub fn application(pid: i32) -> Option<Element> {
        let r = unsafe { AXUIElementCreateApplication(pid) };
        if r.is_null() {
            return None;
        }
        let el = Element(unsafe { CFType::wrap_under_create_rule(r) });
        // 沒回應的程式不要卡住整個列表
        unsafe { AXUIElementSetMessagingTimeout(el.raw(), 0.25) };
        Some(el)
    }

    fn raw(&self) -> CFTypeRef {
        self.0.as_CFTypeRef()
    }

    fn attr(&self, name: &str) -> Option<CFType> {
        let key = CFString::new(name);
        let mut out: CFTypeRef = std::ptr::null();
        let err = unsafe { AXUIElementCopyAttributeValue(self.raw(), key.as_concrete_TypeRef(), &mut out) };
        (err == AX_OK && !out.is_null()).then(|| unsafe { CFType::wrap_under_create_rule(out) })
    }

    pub fn string(&self, name: &str) -> Option<String> {
        self.attr(name)?.downcast::<CFString>().map(|s| s.to_string())
    }

    pub fn bool(&self, name: &str) -> Option<bool> {
        self.attr(name)?.downcast::<CFBoolean>().map(bool::from)
    }

    pub fn windows(&self) -> Vec<Element> {
        let Some(v) = self.attr("AXWindows") else { return Vec::new() };
        if v.type_of() != CFArray::<CFType>::type_id() {
            return Vec::new();
        }
        // SAFETY: 已確認型別是 CFArray；get rule 表示由 `v` 持有、這裡只借用。
        let arr = unsafe { CFArray::<CFType>::wrap_under_get_rule(v.as_CFTypeRef() as _) };
        arr.iter().map(|it| Element(it.clone())).collect()
    }

    pub fn window_id(&self) -> Option<u32> {
        let mut id = 0u32;
        let err = unsafe { _AXUIElementGetWindow(self.raw(), &mut id) };
        (err == AX_OK && id != 0).then_some(id)
    }

    /// 位置（左上角，全域座標，point）。
    pub fn position(&self) -> Option<(f64, f64)> {
        let v = self.attr("AXPosition")?;
        let mut p = [0f64; 2];
        unsafe { AXValueGetValue(v.as_CFTypeRef(), AX_VALUE_CGPOINT, p.as_mut_ptr() as *mut c_void) }
            .then_some((p[0], p[1]))
    }

    pub fn size(&self) -> Option<(f64, f64)> {
        let v = self.attr("AXSize")?;
        let mut s = [0f64; 2];
        unsafe { AXValueGetValue(v.as_CFTypeRef(), AX_VALUE_CGSIZE, s.as_mut_ptr() as *mut c_void) }
            .then_some((s[0], s[1]))
    }

    fn set(&self, name: &str, value: CFTypeRef) -> Result<(), i32> {
        let key = CFString::new(name);
        let err = unsafe { AXUIElementSetAttributeValue(self.raw(), key.as_concrete_TypeRef(), value) };
        if err == AX_OK { Ok(()) } else { Err(err) }
    }

    pub fn set_position(&self, x: f64, y: f64) -> Result<(), i32> {
        let p = [x, y];
        let v = unsafe { AXValueCreate(AX_VALUE_CGPOINT, p.as_ptr() as *const c_void) };
        if v.is_null() {
            return Err(-1);
        }
        let v = unsafe { CFType::wrap_under_create_rule(v) };
        self.set("AXPosition", v.as_CFTypeRef())
    }

    pub fn set_size(&self, w: f64, h: f64) -> Result<(), i32> {
        let s = [w, h];
        let v = unsafe { AXValueCreate(AX_VALUE_CGSIZE, s.as_ptr() as *const c_void) };
        if v.is_null() {
            return Err(-1);
        }
        let v = unsafe { CFType::wrap_under_create_rule(v) };
        self.set("AXSize", v.as_CFTypeRef())
    }

    pub fn set_bool(&self, name: &str, value: bool) -> Result<(), i32> {
        self.set(name, CFBoolean::from(value).as_CFTypeRef())
    }

    pub fn perform(&self, action: &str) {
        let a = CFString::new(action);
        unsafe { AXUIElementPerformAction(self.raw(), a.as_concrete_TypeRef()) };
    }
}

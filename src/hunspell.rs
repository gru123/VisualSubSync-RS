//! Statically linked Hunspell C API.
use encoding_rs::Encoding;
use std::{
    ffi::{CStr, CString, c_char, c_void},
    path::Path,
    ptr,
};
type Handle = *mut c_void;
type List = *mut *mut c_char;
unsafe extern "C" {
    fn Hunspell_create(aff: *const c_char, dic: *const c_char) -> Handle;
    fn Hunspell_destroy(h: Handle);
    fn Hunspell_get_dic_encoding(h: Handle) -> *mut c_char;
    fn Hunspell_spell(h: Handle, word: *const c_char) -> i32;
    fn Hunspell_suggest(h: Handle, list: *mut List, word: *const c_char) -> i32;
    fn Hunspell_free_list(h: Handle, list: *mut List, n: i32);
}
pub struct Hunspell {
    handle: Handle,
    encoding: &'static Encoding,
}
// One owner moves from the loader to the UI thread. No concurrent access.
unsafe impl Send for Hunspell {}
impl Drop for Hunspell {
    fn drop(&mut self) {
        unsafe { Hunspell_destroy(self.handle) }
    }
}
impl Hunspell {
    pub fn open(dir: &Path, code: &str) -> Result<Self, Box<dyn std::error::Error>> {
        // MSVC Hunspell reads UTF-8 paths with the Windows extended path prefix.
        #[cfg(all(windows, target_env = "msvc"))]
        let dir = dir.canonicalize()?;
        let path = |ext: &str| {
            CString::new(
                dir.join(format!("{code}.{ext}"))
                    .to_string_lossy()
                    .as_bytes(),
            )
        };
        let aff = path("aff")?;
        let dic = path("dic")?;
        unsafe {
            let handle = Hunspell_create(aff.as_ptr(), dic.as_ptr());
            if handle.is_null() {
                return Err("Hunspell_create".into());
            }
            let mut engine = Self {
                handle,
                encoding: encoding_rs::UTF_8,
            };
            let label = Hunspell_get_dic_encoding(handle);
            if label.is_null() {
                return Err("Hunspell_get_dic_encoding".into());
            }
            engine.encoding =
                Encoding::for_label(CStr::from_ptr(label).to_bytes()).ok_or("Hunspell encoding")?;
            if code == "pl_PL" && !engine.accepts("żółć") {
                return Err("pl_PL.dic".into());
            }
            Ok(engine)
        }
    }
    fn encode(&self, word: &str) -> Option<CString> {
        let (bytes, _, invalid) = self.encoding.encode(word);
        if invalid {
            return None;
        }
        CString::new(bytes.as_ref()).ok()
    }
    pub fn accepts(&self, word: &str) -> bool {
        self.encode(word)
            .is_some_and(|s| unsafe { Hunspell_spell(self.handle, s.as_ptr()) != 0 })
    }
    pub fn guesses(&self, word: &str) -> Vec<String> {
        let Some(s) = self.encode(word) else {
            return vec![];
        };
        let mut list: List = ptr::null_mut();
        let mut out = vec![];
        unsafe {
            let n = Hunspell_suggest(self.handle, &mut list, s.as_ptr());
            if n > 0 && !list.is_null() {
                for i in 0..n as usize {
                    let bytes = CStr::from_ptr(*list.add(i)).to_bytes();
                    out.push(self.encoding.decode(bytes).0.into_owned());
                }
                Hunspell_free_list(self.handle, &mut list, n);
            }
        }
        out
    }
}

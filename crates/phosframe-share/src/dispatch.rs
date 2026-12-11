//! Minimal late-bound COM automation (IDispatch) – enough to drive Office.

use windows::Win32::System::Com::{
    CLSCTX_LOCAL_SERVER, CLSIDFromProgID, CoCreateInstance, DISPATCH_FLAGS, DISPATCH_METHOD,
    DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, EXCEPINFO, IDispatch,
};
use windows::Win32::System::Ole::GetActiveObject;
use windows::Win32::System::Variant::VARIANT;
use windows::core::{GUID, HSTRING, IUnknown, Interface, PCWSTR};

const LOCALE_USER_DEFAULT: u32 = 0x0400;
const DISPID_PROPERTYPUT: i32 = -3;

#[derive(Clone)]
pub struct Disp(pub IDispatch);

fn err(name: &str, e: windows::core::Error, ex: &EXCEPINFO) -> String {
    let desc = ex.bstrDescription.to_string();
    if desc.is_empty() {
        format!("{name}: {e}")
    } else {
        format!("{name}: {desc}")
    }
}

impl Disp {
    /// The running instance of `prog_id` (e.g. "Word.Application"), or a new one.
    pub fn active_or_new(prog_id: &str) -> Result<(Disp, bool), String> {
        // SAFETY: plain COM calls; COM is initialised by the caller's thread.
        unsafe {
            let clsid =
                CLSIDFromProgID(&HSTRING::from(prog_id)).map_err(|e| format!("{prog_id}: {e}"))?;
            let mut unk: Option<IUnknown> = None;
            if GetActiveObject(&clsid, None, &mut unk).is_ok()
                && let Some(u) = unk
                && let Ok(d) = u.cast::<IDispatch>()
            {
                return Ok((Disp(d), false));
            }
            Ok((Disp::new_instance_clsid(&clsid)?, true))
        }
    }

    /// Always a new instance (used by tests so they never touch the user's open documents).
    pub fn new_instance(prog_id: &str) -> Result<Disp, String> {
        // SAFETY: as above.
        unsafe {
            let clsid =
                CLSIDFromProgID(&HSTRING::from(prog_id)).map_err(|e| format!("{prog_id}: {e}"))?;
            Disp::new_instance_clsid(&clsid)
        }
    }

    unsafe fn new_instance_clsid(clsid: &GUID) -> Result<Disp, String> {
        // SAFETY: out-of-process server creation.
        unsafe {
            CoCreateInstance::<_, IDispatch>(clsid, None, CLSCTX_LOCAL_SERVER)
                .map(Disp)
                .map_err(|e| e.to_string())
        }
    }

    pub fn is_registered(prog_id: &str) -> bool {
        // SAFETY: registry lookup only.
        unsafe { CLSIDFromProgID(&HSTRING::from(prog_id)).is_ok() }
    }

    fn id(&self, name: &str) -> Result<i32, String> {
        let w = HSTRING::from(name);
        let names = [PCWSTR(w.as_ptr())];
        let mut id = 0;
        // SAFETY: one name, one id.
        unsafe {
            self.0
                .GetIDsOfNames(
                    &GUID::zeroed(),
                    names.as_ptr(),
                    1,
                    LOCALE_USER_DEFAULT,
                    &mut id,
                )
                .map_err(|e| format!("{name}: {e}"))?
        };
        Ok(id)
    }

    fn invoke(
        &self,
        name: &str,
        flags: DISPATCH_FLAGS,
        args: &[VARIANT],
    ) -> Result<VARIANT, String> {
        let id = self.id(name)?;
        // COM wants the arguments in reverse order
        let mut rev: Vec<VARIANT> = args.iter().rev().cloned().collect();
        let mut put_id = DISPID_PROPERTYPUT;
        let params = DISPPARAMS {
            rgvarg: if rev.is_empty() {
                std::ptr::null_mut()
            } else {
                rev.as_mut_ptr()
            },
            cArgs: rev.len() as u32,
            rgdispidNamedArgs: if flags == DISPATCH_PROPERTYPUT {
                &mut put_id
            } else {
                std::ptr::null_mut()
            },
            cNamedArgs: (flags == DISPATCH_PROPERTYPUT) as u32,
        };
        let mut result = VARIANT::default();
        let mut ex = EXCEPINFO::default();
        // SAFETY: params point to live values for the call. The EXCEPINFO strings are BSTRs the
        // callee allocated on failure (null otherwise): each is freed once, after it was read.
        unsafe {
            let r = self
                .0
                .Invoke(
                    id,
                    &GUID::zeroed(),
                    LOCALE_USER_DEFAULT,
                    flags,
                    &params,
                    Some(&mut result),
                    Some(&mut ex),
                    None,
                )
                .map_err(|e| err(name, e, &ex));
            std::mem::ManuallyDrop::drop(&mut ex.bstrSource);
            std::mem::ManuallyDrop::drop(&mut ex.bstrDescription);
            std::mem::ManuallyDrop::drop(&mut ex.bstrHelpFile);
            r?;
        }
        Ok(result)
    }

    pub fn get(&self, name: &str) -> Result<VARIANT, String> {
        self.invoke(name, DISPATCH_PROPERTYGET, &[])
    }
    pub fn get_obj(&self, name: &str) -> Result<Disp, String> {
        Self::obj(self.get(name)?, name)
    }
    pub fn get_i32(&self, name: &str) -> Result<i32, String> {
        i32::try_from(&self.get(name)?).map_err(|e| format!("{name}: {e}"))
    }
    pub fn get_f64(&self, name: &str) -> Result<f64, String> {
        f64::try_from(&self.get(name)?).map_err(|e| format!("{name}: {e}"))
    }
    pub fn put(&self, name: &str, v: VARIANT) -> Result<(), String> {
        self.invoke(name, DISPATCH_PROPERTYPUT, &[v]).map(|_| ())
    }
    pub fn call(&self, name: &str, args: &[VARIANT]) -> Result<VARIANT, String> {
        self.invoke(name, DISPATCH_METHOD | DISPATCH_PROPERTYGET, args)
    }
    pub fn call_obj(&self, name: &str, args: &[VARIANT]) -> Result<Disp, String> {
        Self::obj(self.call(name, args)?, name)
    }

    fn obj(v: VARIANT, name: &str) -> Result<Disp, String> {
        windows::Win32::System::Com::IDispatch::try_from(&v)
            .map(Disp)
            .map_err(|e| format!("{name}: {e}"))
    }
}

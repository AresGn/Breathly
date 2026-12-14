//! Création Windows : DACL protégée, accès complet au propriétaire seulement (SEC5).

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

pub(super) fn open_append(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new().create(true).append(true).open(path)?;
    restrict(path)?;
    Ok(file)
}

pub(super) fn open_replace(path: &Path) -> io::Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(path)?;
    restrict(path)?;
    Ok(file)
}

pub(super) fn restrict_file(path: &Path) -> io::Result<()> {
    restrict(path)
}

pub(super) fn create_dir(path: &Path) -> io::Result<()> {
    fs::create_dir(path)?;
    restrict(path)
}

const SDDL_REVISION: u32 = 1;
const SE_FILE_OBJECT: u32 = 1;
const DACL_INFO: u32 = 0x4;
const PROTECTED_DACL: u32 = 0x8000_0000;

fn restrict(path: &Path) -> io::Result<()> {
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let sddl: Vec<u16> = "D:P(A;;FA;;;OW)".encode_utf16().chain(Some(0)).collect();
    let sd = parse_sddl(&sddl)?;
    apply_dacl(&mut wide, dacl_of(sd.0)?)
}

struct Descriptor(*mut std::ffi::c_void);

impl Drop for Descriptor {
    #[allow(
        unsafe_code,
        reason = "LocalFree libère le descripteur alloué par l'API Windows"
    )]
    fn drop(&mut self) {
        if self.0.is_null() {
            return;
        }
        // SAFETY: `self.0` vient de ConvertStringSecurityDescriptorToSecurityDescriptorW.
        unsafe { LocalFree(self.0) };
    }
}

#[allow(
    unsafe_code,
    reason = "ConvertStringSecurityDescriptorToSecurityDescriptorW n'a pas d'équivalent dans std"
)]
fn parse_sddl(sddl: &[u16]) -> io::Result<Descriptor> {
    let mut sd = ptr::null_mut();
    // SAFETY: `sddl` est une chaîne UTF-16 terminée par nul ; `sd` reçoit un pointeur à libérer par LocalFree.
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION,
            &raw mut sd,
            ptr::null_mut(),
        )
    };
    if ok == 0 || sd.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(Descriptor(sd))
    }
}

#[allow(
    unsafe_code,
    reason = "GetSecurityDescriptorDacl n'a pas d'équivalent dans std"
)]
fn dacl_of(sd: *mut std::ffi::c_void) -> io::Result<*mut std::ffi::c_void> {
    let mut present = 0_i32;
    let mut defaulted = 0_i32;
    let mut dacl = ptr::null_mut();
    // SAFETY: `sd` est un descripteur valide pendant l'appel.
    let ok = unsafe {
        GetSecurityDescriptorDacl(sd, &raw mut present, &raw mut dacl, &raw mut defaulted)
    };
    if ok == 0 || present == 0 || dacl.is_null() {
        Err(io::Error::last_os_error())
    } else {
        Ok(dacl)
    }
}

#[allow(
    unsafe_code,
    reason = "SetNamedSecurityInfoW n'a pas d'équivalent dans std"
)]
fn apply_dacl(path: &mut [u16], dacl: *mut std::ffi::c_void) -> io::Result<()> {
    // SAFETY: `path` est un chemin UTF-16 terminé par nul ; `dacl` vit avec le descripteur parent.
    let status = unsafe {
        SetNamedSecurityInfoW(
            path.as_mut_ptr(),
            SE_FILE_OBJECT,
            DACL_INFO | PROTECTED_DACL,
            ptr::null_mut(),
            ptr::null_mut(),
            dacl,
            ptr::null_mut(),
        )
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(
            i32::try_from(status).unwrap_or(i32::MAX),
        ))
    }
}

#[link(name = "advapi32")]
#[allow(
    unsafe_code,
    reason = "ACL Windows : pas d'équivalent dans la bibliothèque standard"
)]
unsafe extern "system" {
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        string_security_descriptor: *const u16,
        string_sd_revision: u32,
        security_descriptor: *mut *mut std::ffi::c_void,
        security_descriptor_size: *mut u32,
    ) -> i32;
    fn GetSecurityDescriptorDacl(
        security_descriptor: *mut std::ffi::c_void,
        dacl_present: *mut i32,
        dacl: *mut *mut std::ffi::c_void,
        dacl_defaulted: *mut i32,
    ) -> i32;
    fn SetNamedSecurityInfoW(
        object_name: *mut u16,
        object_type: u32,
        security_info: u32,
        owner: *mut std::ffi::c_void,
        group: *mut std::ffi::c_void,
        dacl: *mut std::ffi::c_void,
        sacl: *mut std::ffi::c_void,
    ) -> u32;
}

#[link(name = "kernel32")]
#[allow(
    unsafe_code,
    reason = "LocalFree libère le descripteur de sécurité alloué par advapi32"
)]
unsafe extern "system" {
    fn LocalFree(mem: *mut std::ffi::c_void) -> *mut std::ffi::c_void;
}

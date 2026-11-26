//! Pont C vers Doomgeneric — partagé PC + Android
//! Sur PC : link statique libdoom1993_win.lib
//! Sur Android : link dynamique libdoom1993.so
#![allow(dead_code)]

use std::ffi::CString;

#[cfg(not(target_os = "android"))]
#[link(name = "doom1993_win", kind = "static")]
extern "C" {
    fn dg_init_campaign(iwad_path: *const std::os::raw::c_char, arg1: i32, arg2: i32, is_doom2: i32, skill: i32, idkfa: i32);
    fn dg_tick();
    fn dg_get_rgba_buffer(out_w: *mut i32, out_h: *mut i32) -> *const u8;
    fn dg_push_key(pressed: i32, doom_key: u8);
}

#[cfg(target_os = "android")]
#[link(name = "doom1993")]
extern "C" {
    fn dg_init_campaign(iwad_path: *const std::os::raw::c_char, arg1: i32, arg2: i32, is_doom2: i32, skill: i32, idkfa: i32);
    fn dg_tick();
    fn dg_get_rgba_buffer(out_w: *mut i32, out_h: *mut i32) -> *const u8;
    fn dg_push_key(pressed: i32, doom_key: u8);
}

pub struct DoomEngine {
    pub launched: bool,
}

impl DoomEngine {
    pub fn new() -> Self { Self { launched: false } }

    pub fn launch(&mut self, wad_path: &str, is_doom2: bool, arg1: i32, arg2: i32, idkfa: bool) -> bool {
        let c_path = match CString::new(wad_path) { Ok(c) => c, Err(_) => return false };
        unsafe {
            dg_init_campaign(
                c_path.as_ptr(),
                arg1, arg2,
                if is_doom2 { 1 } else { 0 },
                3, // skill 3 = Hurt me plenty
                if idkfa { 1 } else { 0 },
            );
        }
        self.launched = true;
        true
    }

    /// UN tick — appelé par frame UI
    pub fn tick(&mut self) {
        if !self.launched { return; }
        unsafe { dg_tick(); }
    }

    /// Retourne (buffer RGBA, w, h)
    pub fn get_frame(&self) -> Option<(&[u8], u32, u32)> {
        if !self.launched { return None; }
        unsafe {
            let mut w = 0i32;
            let mut h = 0i32;
            let ptr = dg_get_rgba_buffer(&mut w, &mut h);
            if ptr.is_null() || w <= 0 || h <= 0 { return None; }
            let slice = std::slice::from_raw_parts(ptr, (w * h * 4) as usize);
            Some((slice, w as u32, h as u32))
        }
    }

    pub fn push_key(&mut self, pressed: bool, doom_key: u8) {
        if !self.launched { return; }
        unsafe { dg_push_key(pressed as i32, doom_key); }
    }
}

impl Drop for DoomEngine {
    fn drop(&mut self) { /* Doomgeneric n'a pas de shutdown propre */ }
}
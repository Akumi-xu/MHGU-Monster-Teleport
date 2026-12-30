//! MHGU 1.4.0, Relink Recomp. Read actors only through the current sEnemy table.
use core::ptr::read_volatile;

pub fn guest_object(p: u32) -> bool {
    (0x0800_0000..0xa800_0000).contains(&p) && p & 3 == 0
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub actor: u32,
    pub status: u32,
    pub net_id: u16,
}

// Relink's emtrace and mousecam use the status network ID. A custom actor
// may have its vtable on the guest heap and a zero byte at actor + 0x15ea.
// Group 4, life state 2 is the running enemy list. The update bit (0x400)
// can be off while our hide toggle is active.
pub unsafe fn large(actor: u32) -> Option<Target> {
    if !guest_object(actor) {
        return None;
    }
    let flags = unsafe { read_volatile((actor + 0xc) as *const u32) };
    if flags & 0x3ff != ((4 << 3) | 2) {
        return None;
    }
    let status = unsafe { read_volatile((actor + 0x1428) as *const u32) };
    if !guest_object(status) {
        return None;
    }
    let net_id = unsafe { read_volatile((status + 0x1b6) as *const u16) };
    (net_id < 10_000).then_some(Target { actor, status, net_id })
}

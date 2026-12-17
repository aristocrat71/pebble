use std::ffi::c_void;

use crate::Memory;

/// Process names of the local model servers Pebble can use.
const SERVERS: [&str; 3] = ["ollama", "llama-server", "lm studio"];

pub struct MacMemory;

/// The physical footprint, as Activity Monitor shows it. RSS leaves out GPU memory,
/// which holds most of a model on Apple Silicon.
fn footprint(pid: i32) -> u64 {
    let mut info: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    let ptr = &mut info as *mut libc::rusage_info_v2 as *mut libc::rusage_info_t;
    match unsafe { libc::proc_pid_rusage(pid, libc::RUSAGE_INFO_V2, ptr) } {
        0 => info.ri_phys_footprint,
        _ => 0,
    }
}

fn name(pid: i32) -> String {
    let mut buf = [0u8; 256];
    let n = unsafe { libc::proc_name(pid, buf.as_mut_ptr() as *mut c_void, buf.len() as u32) };
    String::from_utf8_lossy(&buf[..n.max(0) as usize]).to_lowercase()
}

fn all_pids() -> Vec<i32> {
    let mut pids = vec![0i32; 8192];
    let bytes = (pids.len() * size_of::<i32>()) as i32;
    let n = unsafe { libc::proc_listallpids(pids.as_mut_ptr() as *mut c_void, bytes) };
    pids.truncate(n.max(0) as usize);
    pids
}

const MB: u64 = 1024 * 1024;

impl Memory for MacMemory {
    fn pebble_mb(&self) -> u64 {
        footprint(std::process::id() as i32) / MB
    }

    fn model_server_mb(&self) -> u64 {
        let servers = all_pids().into_iter().filter(|&p| {
            let n = name(p);
            SERVERS.iter().any(|s| n.starts_with(s))
        });
        servers.map(footprint).sum::<u64>() / MB
    }
}

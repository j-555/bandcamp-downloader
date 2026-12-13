use std::io;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateJobObjectW(attrs: usize, name: usize) -> isize;
    fn SetInformationJobObject(job: isize, class: u32, info: *const Limits, len: u32) -> i32;
    fn AssignProcessToJobObject(job: isize, process: isize) -> i32;
    fn GetCurrentProcess() -> isize;
    fn CloseHandle(handle: isize) -> i32;
}

// win64 extended limits have two time fields, flags and zeroed optional limits
#[repr(C)]
struct Limits {
    times: [i64; 2],
    flags: u32,
    remaining: [u32; 31],
}

pub fn supervise() -> io::Result<()> {
    let info = Limits {
        times: [0; 2],
        flags: 0x2000,
        remaining: [0; 31],
    };
    let len = std::mem::size_of::<Limits>() as u32;
    // safety: the win64 buffer is live for the call. the non-inheritable job handle
    // stays open for this process lifetime so windows kills its children even on crash.
    unsafe {
        let job = CreateJobObjectW(0, 0);
        if job == 0 {
            return Err(io::Error::last_os_error());
        }
        if SetInformationJobObject(job, 9, &info, len) == 0
            || AssignProcessToJobObject(job, GetCurrentProcess()) == 0
        {
            let e = io::Error::last_os_error();
            CloseHandle(job);
            return Err(e);
        }
    }
    Ok(())
}

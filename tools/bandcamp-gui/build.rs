use std::{env, fs, io, path::PathBuf, process::Command};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=assets/stray.ico");
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or(io::ErrorKind::NotFound)?);
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").ok_or(io::ErrorKind::NotFound)?)
        .join(r"Windows Kits\10\bin");
    let rc = fs::read_dir(sdk)?
        .filter_map(Result::ok)
        .map(|d| d.path().join(r"x64\rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .ok_or_else(|| io::Error::other("install the windows sdk"))?;
    let res = out.join("icon.res");
    fs::write(out.join("icon.rc"), "1 ICON \"assets/stray.ico\"\n")?;
    if !Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(out.join("icon.rc"))
        .status()?
        .success()
    {
        return Err(io::Error::other("icon compilation failed"));
    }
    println!("cargo:rustc-link-arg={}", res.display());
    Ok(())
}

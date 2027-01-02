//! Both compatibility recipes publish one verified, same-volume candidate.
//! Mounted data is journalled by its owner. The image rename is the commit point.
//! No in-place patching, no delete-then-rename fallback, no elevation.
use super::*;

pub fn lock(root: &Path) -> Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    let home = root.join("GT99Manager");
    let path = home.join("sync.lock");
    guard(&path)?;
    fs::create_dir_all(&home)?;
    Ok(fs::OpenOptions::new()
        .share_mode(0)
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?)
}
pub fn commit(root: &Path, old: &str, image: &[u8]) -> Result<()> {
    wings::commit(root,old,image)
}
pub fn publish(root:&Path,old:&str,image:&[u8])->Result<()>{
    let target = root.join("game.exe");
    let home = root.join("GT99Manager");
    guard(&home)?;
    fs::create_dir_all(&home)?;
    packages::space(root, image.len() as u64)?;
    let next = home.join(format!("image-{}.pending", std::process::id()));
    absent(&next)?;
    put(&next, image)?;
    // A newly written Windows image can still be held by an indexing or
    // scanning handle. Never delete the target or relax the preconditions.
    let expected = hex(image);
    let result = (|| -> Result<()> {
        for attempt in 0..=6 {
            if attempt != 0 {
                std::thread::sleep(std::time::Duration::from_millis(250 * attempt));
                verify(&next, &expected)?;
            }
            library::idle(root)?;
            verify(&target, old)?;
            match fs::rename(&next, &target) {
                Ok(()) => return verify(&target, &expected),
                Err(e) if attempt < 6 && matches!(e.raw_os_error(),Some(5|32|33)) => continue,
                Err(e) => return Err(format!("Windows could not switch game.exe ({e}). Close the game and other programs using this folder, then retry.").into()),
            }
        }
        unreachable!()
    })();
    if result.is_err() && verify(&next, &expected).is_ok() {
        let _ = fs::remove_file(next);
    }
    result
}

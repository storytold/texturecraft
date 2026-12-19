//! Bounded reads of regular files for native imports

use std::path::Path;

pub(crate) fn read_regular(path: &Path, max_bytes: u64) -> std::result::Result<Vec<u8>, String> {
    // Reject links and special files before opening; check the opened handle again below
    let metadata = std::fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("it is not a regular file".into());
    }

    #[cfg(unix)]
    let file = {
        use rustix::fs::{Mode, OFlags, open};

        // NONBLOCK avoids waiting if a regular file is replaced by a pipe during open
        let descriptor =
            open(path, OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC, Mode::empty()).map_err(|error| error.to_string())?;
        std::fs::File::from(descriptor)
    };
    #[cfg(not(unix))]
    let file = {
        let mut options = std::fs::OpenOptions::new();
        options.read(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt as _;

            // FILE_FLAG_OPEN_REPARSE_POINT opens a replaced link itself instead of its target
            const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
            options.custom_flags(OPEN_REPARSE_POINT);
        }
        options.open(path).map_err(|error| error.to_string())?
    };
    let metadata = file.metadata().map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err("it is not a regular file".into());
    }

    if metadata.len() > max_bytes {
        return Err(format!("the file exceeds the limit of {max_bytes} bytes"));
    }

    // The whole file is reserved up front, and one that grows or shrinks during the read is an error
    texturecraft_formats::read_whole(file, metadata.len(), path).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regular_reads_enforce_the_limit_and_reject_links() {
        let path = std::env::temp_dir().join(format!("tc_pbr_read_{}", std::process::id()));
        std::fs::write(&path, [1u8; 16]).unwrap();

        assert_eq!(read_regular(&path, 16).unwrap(), [1u8; 16]);
        assert!(read_regular(&path, 15).unwrap_err().contains("limit"));
        #[cfg(unix)]
        {
            let link = path.with_extension("link");
            std::os::unix::fs::symlink(&path, &link).unwrap();

            assert!(read_regular(&link, 16).unwrap_err().contains("regular file"));
            std::fs::remove_file(link).unwrap();
        }
        std::fs::remove_file(path).unwrap();
    }
}

//! Minimal valid ext4 image used as the userdata seed.
//!
//! Ported from the Electron build's `src/core/userdata.js` — the reasoning
//! there was hard-won, do not "simplify" it away:
//! 1. The system image ships a 1MB all-zero `userdata.img` placeholder;
//!    formatting is supposed to be done by avdmanager/mke2fs, which we skip
//!    (we write config.ini and launch the emulator directly, and the
//!    emulator bundles e2fsck/resize2fs but NOT mke2fs). An all-zero /data
//!    makes the kernel report "Invalid ext4 superblock" and the guest loops
//!    in recovery — adbd never comes up.
//! 2. Block size must be 4096: Android /data uses metadata encryption
//!    (dm-default-key, 4096 logical block); a 1KB-block fs fails to mount.
//! 3. EXT4_FEATURE_INCOMPAT_ENCRYPT (0x10000) must be set or vold's
//!    `cryptfs init_user0` fails. But the emulator's bundled resize2fs
//!    (e2fsprogs 1.42.12) doesn't know that flag and refuses to run, so the
//!    seed is built WITHOUT it, grown to partition size, then the flag is
//!    patched back in (see runtime::ensure_data_partition).

use std::fs::OpenOptions;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

pub const BLOCK: u32 = 4096;
const INODE_SIZE: u32 = 128;
const FIRST_INO: u32 = 11;

const COMPAT_EXT_ATTR: u32 = 0x8; // without it setxattr fails -> SELinux labels break
const COMPAT_DIR_INDEX: u32 = 0x20;
const INCOMPAT_FILETYPE: u32 = 0x2;
pub const INCOMPAT_ENCRYPT: u32 = 0x10000;
const RO_COMPAT_SPARSE_SUPER: u32 = 0x1;
const RO_COMPAT_LARGE_FILE: u32 = 0x2;

fn put_u32(buf: &mut [u8], off: usize, v: u32) {
    buf[off..off + 4].copy_from_slice(&v.to_le_bytes());
}
fn put_u16(buf: &mut [u8], off: usize, v: u16) {
    buf[off..off + 2].copy_from_slice(&v.to_le_bytes());
}

/// Build a 64MB empty ext4 image. `encrypt=false` omits the ENCRYPT flag so
/// the emulator's old resize2fs will grow it; patch it back afterwards.
pub fn build_empty_ext4(size_mb: u32, encrypt: bool) -> Vec<u8> {
    let size_mb = size_mb.clamp(8, 96);
    let blocks = (size_mb * 1024 * 1024) / BLOCK;
    let blocks_per_group = blocks.min(8 * BLOCK);

    let mut inodes = (blocks / 4).max(256);
    inodes = inodes.div_ceil(8) * 8;
    let inode_table_blocks = (inodes * INODE_SIZE).div_ceil(BLOCK);

    const GD_BLOCK: u32 = 1;
    const BB_BLOCK: u32 = 2;
    const IB_BLOCK: u32 = 3;
    const ITABLE_BLOCK: u32 = 4;
    let dir_block = ITABLE_BLOCK + inode_table_blocks;
    let used_blocks = dir_block + 1;

    let mut buf = vec![0u8; (blocks * BLOCK) as usize];
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as u32)
        .unwrap_or(0);
    let sb = 1024usize; // superblock lives at offset 1024

    // ---- superblock ----
    let reserved = blocks * 5 / 100;
    put_u32(&mut buf, sb, inodes); // s_inodes_count
    put_u32(&mut buf, sb + 0x04, blocks); // s_blocks_count_lo
    put_u32(&mut buf, sb + 0x08, reserved); // s_r_blocks_count
    put_u32(&mut buf, sb + 0x0C, blocks - used_blocks); // s_free_blocks_count
    put_u32(&mut buf, sb + 0x10, inodes - (FIRST_INO - 1)); // s_free_inodes_count
    put_u32(&mut buf, sb + 0x14, 0); // s_first_data_block (0 for 4K)
    put_u32(&mut buf, sb + 0x18, 2); // s_log_block_size = 2 -> 4096
    put_u32(&mut buf, sb + 0x1C, 2); // s_log_cluster_size (must equal block size)
    put_u32(&mut buf, sb + 0x20, blocks_per_group);
    put_u32(&mut buf, sb + 0x24, blocks_per_group);
    put_u32(&mut buf, sb + 0x28, inodes); // s_inodes_per_group
    put_u32(&mut buf, sb + 0x2C, now); // s_mtime
    put_u32(&mut buf, sb + 0x30, now); // s_wtime
    put_u16(&mut buf, sb + 0x34, 0); // s_mnt_count
    put_u16(&mut buf, sb + 0x36, 0xFFFF); // s_max_mnt_count
    put_u16(&mut buf, sb + 0x38, 0xEF53); // magic
    put_u16(&mut buf, sb + 0x3A, 1); // s_state = clean
    put_u16(&mut buf, sb + 0x3C, 1); // s_errors = continue (never 0)
    put_u16(&mut buf, sb + 0x3E, 0); // s_minor_rev_level
    put_u32(&mut buf, sb + 0x40, now); // s_lastcheck
    put_u32(&mut buf, sb + 0x44, 0); // s_checkinterval
    put_u32(&mut buf, sb + 0x48, 0); // s_creator_os = Linux
    put_u32(&mut buf, sb + 0x4C, 1); // s_rev_level = dynamic
    put_u32(&mut buf, sb + 0x54, FIRST_INO); // s_first_ino
    put_u16(&mut buf, sb + 0x58, INODE_SIZE as u16);
    put_u16(&mut buf, sb + 0x5A, 0); // s_block_group_nr
    put_u32(&mut buf, sb + 0x5C, COMPAT_EXT_ATTR | COMPAT_DIR_INDEX);
    put_u32(
        &mut buf,
        sb + 0x60,
        INCOMPAT_FILETYPE | if encrypt { INCOMPAT_ENCRYPT } else { 0 },
    );
    put_u32(&mut buf, sb + 0x64, RO_COMPAT_SPARSE_SUPER | RO_COMPAT_LARGE_FILE);
    // s_uuid (same bytes as the Electron build: "apkstart001" in hex)
    let uuid: [u8; 16] = [
        0x61, 0x70, 0x6b, 0x73, 0x74, 0x61, 0x72, 0x74, 0x30, 0x30, 0x31, 0, 0, 0, 0, 0,
    ];
    buf[sb + 0x68..sb + 0x68 + 16].copy_from_slice(&uuid);
    buf[sb + 0x78..sb + 0x78 + 4].copy_from_slice(b"data"); // s_volume_name
    buf[sb + 0x88..sb + 0x88 + 5].copy_from_slice(b"/data"); // s_last_mounted
    put_u32(&mut buf, sb + 0x274, 1); // encryption: AES-256-XTS
    put_u32(&mut buf, sb + 0x278, 2); // encryption: AES-256-CTS
    buf[sb + 0xFC] = 2; // s_def_hash_version = half_md4
    put_u16(&mut buf, sb + 0xFE, 0); // s_desc_size

    // ---- group descriptor (block 1) ----
    let gd = (GD_BLOCK * BLOCK) as usize;
    put_u32(&mut buf, gd, BB_BLOCK); // bg_block_bitmap
    put_u32(&mut buf, gd + 0x04, IB_BLOCK); // bg_inode_bitmap
    put_u32(&mut buf, gd + 0x08, ITABLE_BLOCK); // bg_inode_table
    put_u16(&mut buf, gd + 0x0C, (blocks_per_group - used_blocks) as u16);
    put_u16(&mut buf, gd + 0x0E, (inodes - FIRST_INO + 1) as u16);
    put_u16(&mut buf, gd + 0x10, 1); // bg_used_dirs_count
    put_u16(&mut buf, gd + 0x12, 0); // bg_flags

    // ---- block bitmap (block 2): bit i <-> block i ----
    let bb = (BB_BLOCK * BLOCK) as usize;
    for blk in 0..used_blocks {
        buf[bb + (blk >> 3) as usize] |= 1 << (blk & 7);
    }
    // Padding bits beyond the real block count must be set.
    for bit in blocks..blocks_per_group {
        buf[bb + (bit >> 3) as usize] |= 1 << (bit & 7);
    }

    // ---- inode bitmap (block 3): inodes 1..10 reserved ----
    let ib = (IB_BLOCK * BLOCK) as usize;
    for i in 0..FIRST_INO - 1 {
        buf[ib + (i >> 3) as usize] |= 1 << (i & 7);
    }

    // ---- root inode (inode 2) ----
    let root = (ITABLE_BLOCK * BLOCK + INODE_SIZE) as usize;
    put_u16(&mut buf, root, 0x41ED); // S_IFDIR | 0755
    put_u32(&mut buf, root + 0x04, BLOCK); // i_size
    put_u32(&mut buf, root + 0x08, now); // i_atime
    put_u32(&mut buf, root + 0x0C, now); // i_ctime
    put_u32(&mut buf, root + 0x10, now); // i_mtime
    put_u16(&mut buf, root + 0x1A, 2); // i_links_count
    put_u32(&mut buf, root + 0x1C, BLOCK / 512); // i_blocks (512B units)
    put_u32(&mut buf, root + 0x28, dir_block); // i_block[0]

    // ---- root directory block ----
    let dir = (dir_block * BLOCK) as usize;
    put_u32(&mut buf, dir, 2); // "." -> inode 2
    put_u16(&mut buf, dir + 4, 12); // rec_len
    buf[dir + 6] = 1; // name_len
    buf[dir + 7] = 2; // file_type = DIR
    buf[dir + 8] = b'.';
    put_u32(&mut buf, dir + 12, 2); // ".." -> inode 2
    put_u16(&mut buf, dir + 16, (BLOCK - 12) as u16);
    buf[dir + 18] = 2;
    buf[dir + 19] = 2;
    buf[dir + 20] = b'.';
    buf[dir + 21] = b'.';

    buf
}

fn read_superblock_head(file: &Path) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(file).ok()?;
    let mut head = vec![0u8; 2048];
    let n = f.read(&mut head).ok()?;
    if n < 2048 {
        return None;
    }
    Some(head)
}

/// Does the image carry a valid ext4 magic? (all-zero/corrupt -> rebuild)
pub fn has_ext4_superblock(file: &Path) -> bool {
    match read_superblock_head(file) {
        Some(head) => u16::from_le_bytes([head[1024 + 0x38], head[1024 + 0x39]]) == 0xEF53,
        None => false,
    }
}

/// Filesystem's own capacity in bytes (file size alone can lie when
/// qemu-img grew the file but resize2fs never ran).
pub fn fs_bytes(file: &Path) -> u64 {
    let Some(head) = read_superblock_head(file) else {
        return 0;
    };
    if u16::from_le_bytes([head[1024 + 0x38], head[1024 + 0x39]]) != 0xEF53 {
        return 0;
    }
    let blocks_lo = u32::from_le_bytes([
        head[1024 + 4],
        head[1024 + 5],
        head[1024 + 6],
        head[1024 + 7],
    ]) as u64;
    let log_block = u32::from_le_bytes([
        head[1024 + 0x18],
        head[1024 + 0x19],
        head[1024 + 0x1A],
        head[1024 + 0x1B],
    ]);
    // ext4 block sizes are 1K/2K/4K (log 0..=2). Anything else is
    // a corrupt/hostile header: shifting by it would overflow,
    // and masking it would invent a capacity. Report 0.
    if log_block > 2 {
        return 0;
    }
    let block_size = 1024u64 << log_block;
    blocks_lo.checked_mul(block_size).unwrap_or(0)
}

fn patch_incompat(file: &Path, set: bool) -> std::io::Result<()> {
    let mut f = OpenOptions::new().read(true).write(true).open(file)?;
    let at = 1024 + 0x60; // s_feature_incompat
    f.seek(SeekFrom::Start(at))?;
    let mut b = [0u8; 4];
    f.read_exact(&mut b)?;
    let mut v = u32::from_le_bytes(b);
    if set {
        v |= INCOMPAT_ENCRYPT;
    } else {
        v &= !INCOMPAT_ENCRYPT;
    }
    f.seek(SeekFrom::Start(at))?;
    f.write_all(&v.to_le_bytes())
}

/// Patch the ENCRYPT flag back in after resize2fs has grown the fs.
pub fn set_encrypt_flag(file: &Path) -> std::io::Result<()> {
    patch_incompat(file, true)
}

/// Remove the ENCRYPT flag so the old bundled resize2fs will run.
pub fn clear_encrypt_flag(file: &Path) -> std::io::Result<()> {
    patch_incompat(file, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_has_valid_superblock() {
        let img = build_empty_ext4(64, false);
        assert_eq!(img.len(), 64 * 1024 * 1024);
        assert_eq!(
            u16::from_le_bytes([img[1024 + 0x38], img[1024 + 0x39]]),
            0xEF53
        );
        // 4K blocks
        assert_eq!(
            u32::from_le_bytes([
                img[1024 + 0x18],
                img[1024 + 0x19],
                img[1024 + 0x1A],
                img[1024 + 0x1B]
            ]),
            2
        );
        // no ENCRYPT flag when encrypt=false
        let incompat = u32::from_le_bytes([
            img[1024 + 0x60],
            img[1024 + 0x61],
            img[1024 + 0x62],
            img[1024 + 0x63],
        ]);
        assert_eq!(incompat & INCOMPAT_ENCRYPT, 0);
        assert_ne!(incompat & INCOMPAT_FILETYPE, 0);
    }

    #[test]
    fn fs_bytes_rejects_bad_log_block() {
        let dir = std::env::temp_dir().join(format!("droidnest-userdata-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("userdata-qemu.img");
        std::fs::write(&p, build_empty_ext4(64, false)).unwrap();
        assert_eq!(fs_bytes(&p), 64 * 1024 * 1024);
        // Corrupt s_log_block_size: must return 0, not overflow.
        let mut img = build_empty_ext4(8, false);
        img[1024 + 0x18..1024 + 0x1C].copy_from_slice(&63u32.to_le_bytes());
        std::fs::write(&p, &img).unwrap();
        assert_eq!(fs_bytes(&p), 0);
        img[1024 + 0x18..1024 + 0x1C].copy_from_slice(&3u32.to_le_bytes());
        std::fs::write(&p, &img).unwrap();
        assert_eq!(fs_bytes(&p), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn seed_with_encrypt_flag() {
        let img = build_empty_ext4(64, true);
        let incompat = u32::from_le_bytes([
            img[1024 + 0x60],
            img[1024 + 0x61],
            img[1024 + 0x62],
            img[1024 + 0x63],
        ]);
        assert_ne!(incompat & INCOMPAT_ENCRYPT, 0);
    }
}

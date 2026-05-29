//! `cargo xtask uf2 <elf> <out.uf2> [family_hex]` — convert a firmware ELF to a
//! UF2 image using the project's own `mtsc-boot` block engine (SYS-SPEC §5.2).
//!
//! Loadable `PT_LOAD` segments are emitted at their *physical* address (LMA),
//! which is what flashing requires (e.g. `.data`'s load address is in flash,
//! not its RAM run address).

use mtsc_boot::uf2::{Uf2Builder, RP2040_FAMILY_ID};
use object::elf::{FileHeader32, PT_LOAD};
use object::read::elf::{FileHeader, ProgramHeader};
use object::Endianness;
use std::path::Path;

pub fn convert(elf_path: &str, out_path: &str, family: u32) -> Result<(), String> {
    let data = std::fs::read(elf_path).map_err(|e| format!("read {elf_path}: {e}"))?;
    let header =
        FileHeader32::<Endianness>::parse(&*data).map_err(|e| format!("parse ELF32: {e}"))?;
    let endian = header.endian().map_err(|e| format!("endian: {e}"))?;
    let phs =
        header.program_headers(endian, &*data).map_err(|e| format!("program headers: {e}"))?;

    // Collect loadable segments by physical (load) address.
    let mut segs: Vec<(u32, &[u8])> = Vec::new();
    for ph in phs {
        if ph.p_type(endian) != PT_LOAD {
            continue;
        }
        let filesz = ph.p_filesz(endian) as usize;
        if filesz == 0 {
            continue;
        }
        let offset = ph.p_offset(endian) as usize;
        let paddr = ph.p_paddr(endian);
        let seg = data
            .get(offset..offset + filesz)
            .ok_or_else(|| format!("segment file range out of bounds at {offset:#x}"))?;
        segs.push((paddr, seg));
    }
    if segs.is_empty() {
        return Err("no loadable PT_LOAD segments found".into());
    }

    // The RP2040 bootrom programs 256-byte flash pages and requires
    // 256-byte-aligned block addresses. Coalesce all segments into one
    // contiguous image based at a 256-aligned address, padding gaps, so every
    // emitted block is page-aligned (matching elf2uf2/picotool behavior).
    let align = mtsc_boot::uf2::UF2_PAYLOAD as u32; // 256
    let min_addr = segs.iter().map(|(a, _)| *a).min().unwrap();
    let max_end = segs.iter().map(|(a, b)| *a + b.len() as u32).max().unwrap();
    let base = min_addr & !(align - 1);
    let size = ((max_end - base).div_ceil(align) * align) as usize;
    let mut image_bytes = vec![0u8; size];
    for (addr, bytes) in &segs {
        let start = (*addr - base) as usize;
        image_bytes[start..start + bytes.len()].copy_from_slice(bytes);
    }
    let segments = segs.len();
    let bytes_total: usize = segs.iter().map(|(_, b)| b.len()).sum();

    let mut builder = Uf2Builder::new(family);
    builder.add_segment(base, &image_bytes);
    let image = builder.build();
    std::fs::write(out_path, &image).map_err(|e| format!("write {out_path}: {e}"))?;
    eprintln!(
        "uf2: {segments} segment(s), {bytes_total} bytes -> {} blocks, {} ({} bytes), family {family:#010x}",
        image.len() / mtsc_boot::uf2::UF2_BLOCK_SIZE,
        Path::new(out_path).display(),
        image.len(),
    );
    Ok(())
}

/// Parse the CLI args for the `uf2` subcommand.
pub fn run(args: &[String]) -> bool {
    let (elf, out) = match (args.first(), args.get(1)) {
        (Some(e), Some(o)) => (e.as_str(), o.as_str()),
        _ => {
            eprintln!("usage: cargo xtask uf2 <elf> <out.uf2> [family_hex]");
            return false;
        }
    };
    let family = args
        .get(2)
        .map(|s| {
            let s = s.trim_start_matches("0x");
            u32::from_str_radix(s, 16).unwrap_or(RP2040_FAMILY_ID)
        })
        .unwrap_or(RP2040_FAMILY_ID);
    match convert(elf, out, family) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("uf2: {e}");
            false
        }
    }
}

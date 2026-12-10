//! Tests against a synthetic PE32+ image built byte by byte.
//!
//! The fixture writes every field at the offset given by the PE/COFF
//! specification (literal numbers below, deliberately not taken from
//! [`crate::layout`]), so the layout constants and the parser are both
//! checked against an independent description of the format.

use object::LittleEndian as LE;
use object::read::pe::{ImageNtHeaders, ImageOptionalHeader, PeFile64};

use crate::layout::{self, dir, dll_flags, file_flags, subsystem};
use crate::{ImageInfo, MACHINE_AMD64, PeError};

const E_LFANEW: usize = 0x40;
const FILE_HEADER_OFFSET: usize = 0x44;
const OPT_OFFSET: usize = 0x58;
/// `IMAGE_OPTIONAL_HEADER64` with 16 data directories.
const OPT_SIZE: usize = 0xF0;
const NUM_DIRS: u32 = 16;
const SECTION_TABLE_OFFSET: usize = 0x148;
/// End of the single `IMAGE_SECTION_HEADER`: the last header byte the
/// parser needs.
const HEADERS_END: usize = 0x170;
const FILE_LEN: usize = 0x400;

const TIMESTAMP: u32 = 0x6123_4567;
const IMAGE_BASE: u64 = 0x1_4000_0000;
const SECTION_ALIGNMENT: u32 = 0x1000;
const FILE_ALIGNMENT: u32 = 0x200;
const SIZE_OF_IMAGE: u32 = 0x2000;
const SIZE_OF_HEADERS: u32 = 0x200;
const CHECKSUM: u32 = 0x0000_BEEF;
const DLL_CHARACTERISTICS: u16 =
    dll_flags::HIGH_ENTROPY_VA | dll_flags::DYNAMIC_BASE | dll_flags::NX_COMPAT;
const STACK_RESERVE: u64 = 0x0010_0000;
const STACK_COMMIT: u64 = 0x2000;
const HEAP_RESERVE: u64 = 0x0020_0000;
const HEAP_COMMIT: u64 = 0x3000;
/// `IMAGE_FILE_EXECUTABLE_IMAGE | IMAGE_FILE_LARGE_ADDRESS_AWARE`.
const EXE_CHARACTERISTICS: u16 = 0x0022;

const TEXT_RVA: u32 = 0x1000;
/// Smaller than the raw size: the tail of the raw data is file padding.
const TEXT_VIRTUAL_SIZE: u32 = 0x180;
const TEXT_FILE_OFFSET: u32 = 0x200;
const TEXT_FILE_SIZE: u32 = 0x200;
/// `IMAGE_SCN_CNT_CODE | IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_MEM_READ`.
const TEXT_CHARACTERISTICS: u32 = 0x6000_0020;
const ENTRY_RVA: u32 = 0x1010;
/// `xor eax, eax; ret`.
const ENTRY_CODE: [u8; 3] = [0x31, 0xC0, 0xC3];
/// Last byte of `.text` that is backed by file data in memory.
const LAST_BYTE: u8 = 0x90;
const FILLER: u8 = 0xCC;

/// Exception directory: present but never parsed, so any RVA will do.
const EXCEPTION_RVA: u32 = 0x1120;
const EXCEPTION_SIZE: u32 = 0x18;

#[derive(Clone, Copy)]
struct Spec {
    machine: u16,
    magic: u16,
    subsystem: u16,
    characteristics: u16,
}

const EXE: Spec = Spec {
    machine: MACHINE_AMD64,
    magic: 0x20B,
    subsystem: subsystem::XBOX,
    characteristics: EXE_CHARACTERISTICS,
};

fn put_u16(d: &mut [u8], at: usize, v: u16) {
    d[at..at + 2].copy_from_slice(&v.to_le_bytes());
}

fn put_u32(d: &mut [u8], at: usize, v: u32) {
    d[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

fn put_u64(d: &mut [u8], at: usize, v: u64) {
    d[at..at + 8].copy_from_slice(&v.to_le_bytes());
}

fn get_u16(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn build(spec: Spec) -> Vec<u8> {
    let mut d = vec![0u8; FILE_LEN];

    // IMAGE_DOS_HEADER: e_magic, e_lfanew.
    d[0..2].copy_from_slice(b"MZ");
    put_u32(&mut d, 0x3C, E_LFANEW as u32);

    d[E_LFANEW..E_LFANEW + 4].copy_from_slice(b"PE\0\0");

    // IMAGE_FILE_HEADER.
    let fh = FILE_HEADER_OFFSET;
    put_u16(&mut d, fh, spec.machine);
    put_u16(&mut d, fh + 2, 1); // NumberOfSections
    put_u32(&mut d, fh + 4, TIMESTAMP);
    put_u16(&mut d, fh + 16, OPT_SIZE as u16);
    put_u16(&mut d, fh + 18, spec.characteristics);

    // IMAGE_OPTIONAL_HEADER64.
    let opt = OPT_OFFSET;
    put_u16(&mut d, opt, spec.magic);
    d[opt + 2] = 14; // MajorLinkerVersion
    put_u32(&mut d, opt + 4, TEXT_FILE_SIZE); // SizeOfCode
    put_u32(&mut d, opt + 16, ENTRY_RVA);
    put_u32(&mut d, opt + 20, TEXT_RVA); // BaseOfCode
    put_u64(&mut d, opt + 24, IMAGE_BASE);
    put_u32(&mut d, opt + 32, SECTION_ALIGNMENT);
    put_u32(&mut d, opt + 36, FILE_ALIGNMENT);
    put_u16(&mut d, opt + 40, 10); // MajorOperatingSystemVersion
    put_u16(&mut d, opt + 48, 10); // MajorSubsystemVersion
    put_u32(&mut d, opt + 56, SIZE_OF_IMAGE);
    put_u32(&mut d, opt + 60, SIZE_OF_HEADERS);
    put_u32(&mut d, opt + 64, CHECKSUM);
    put_u16(&mut d, opt + 68, spec.subsystem);
    put_u16(&mut d, opt + 70, DLL_CHARACTERISTICS);
    put_u64(&mut d, opt + 72, STACK_RESERVE);
    put_u64(&mut d, opt + 80, STACK_COMMIT);
    put_u64(&mut d, opt + 88, HEAP_RESERVE);
    put_u64(&mut d, opt + 96, HEAP_COMMIT);
    put_u32(&mut d, opt + 108, NUM_DIRS);
    // DataDirectory[3] (exception).
    put_u32(&mut d, opt + 112 + 3 * 8, EXCEPTION_RVA);
    put_u32(&mut d, opt + 112 + 3 * 8 + 4, EXCEPTION_SIZE);

    // IMAGE_SECTION_HEADER for .text.
    let sh = SECTION_TABLE_OFFSET;
    d[sh..sh + 8].copy_from_slice(b".text\0\0\0");
    put_u32(&mut d, sh + 8, TEXT_VIRTUAL_SIZE);
    put_u32(&mut d, sh + 12, TEXT_RVA);
    put_u32(&mut d, sh + 16, TEXT_FILE_SIZE);
    put_u32(&mut d, sh + 20, TEXT_FILE_OFFSET);
    put_u32(&mut d, sh + 36, TEXT_CHARACTERISTICS);

    // .text raw data: int3 filler, the entry point code and a sentinel at
    // the last byte backed in memory; the raw tail past it stays zero.
    let text = TEXT_FILE_OFFSET as usize;
    let vs = TEXT_VIRTUAL_SIZE as usize;
    d[text..text + vs].fill(FILLER);
    let entry = text + (ENTRY_RVA - TEXT_RVA) as usize;
    d[entry..entry + ENTRY_CODE.len()].copy_from_slice(&ENTRY_CODE);
    d[text + vs - 1] = LAST_BYTE;

    d
}

/// A copy of the image starting on an 8-byte boundary.
///
/// `object` is built without its `unaligned` feature, so header structs are
/// read in place and need their natural alignment; a plain `Vec<u8>` only
/// gets that from the allocator by accident.
struct Aligned {
    buf: Vec<u8>,
    start: usize,
    len: usize,
}

impl Aligned {
    fn new(bytes: &[u8]) -> Self {
        let mut buf = vec![0u8; bytes.len() + 8];
        let start = buf.as_ptr().align_offset(8);
        buf[start..start + bytes.len()].copy_from_slice(bytes);
        Aligned {
            buf,
            start,
            len: bytes.len(),
        }
    }

    fn bytes(&self) -> &[u8] {
        &self.buf[self.start..self.start + self.len]
    }
}

fn parse(spec: Spec) -> (Aligned, ImageInfo) {
    let image = Aligned::new(&build(spec));
    let info = ImageInfo::parse(image.bytes()).expect("fixture parses");
    (image, info)
}

#[test]
fn parses_header_fields() {
    let (_, info) = parse(EXE);
    assert_eq!(info.machine, MACHINE_AMD64);
    assert_eq!(info.characteristics, EXE_CHARACTERISTICS);
    assert_eq!(info.timestamp, TIMESTAMP);
    assert_eq!(info.subsystem, subsystem::XBOX);
    assert_eq!(info.subsystem_name(), "xbox");
    assert_eq!(info.dll_characteristics, DLL_CHARACTERISTICS);
    assert_eq!(info.image_base, IMAGE_BASE);
    assert_eq!(info.size_of_image, SIZE_OF_IMAGE);
    assert_eq!(info.entry_rva, ENTRY_RVA);
    assert_eq!(info.stack_reserve, STACK_RESERVE);
    assert_eq!(info.stack_commit, STACK_COMMIT);
    assert!(!info.is_dll());

    assert!(info.imports.is_empty());
    assert!(info.delay_imports.is_empty());
    assert!(info.exports.is_empty());
    assert_eq!(info.import_count(), 0);
    assert!(info.tls.is_none());
    assert!(info.codeview.is_none());
    assert!(!info.has_relocations);
    assert!(info.has_exception_table);
    assert!(!info.has_load_config);
}

#[test]
fn parses_section_table() {
    let (_, info) = parse(EXE);
    assert_eq!(info.sections.len(), 1);
    let text = &info.sections[0];
    assert_eq!(text.name, ".text");
    assert_eq!(text.rva, TEXT_RVA);
    assert_eq!(text.virtual_size, TEXT_VIRTUAL_SIZE);
    assert_eq!(text.file_offset, TEXT_FILE_OFFSET);
    assert_eq!(text.file_size, TEXT_FILE_SIZE);
    assert_eq!(text.characteristics, TEXT_CHARACTERISTICS);
}

#[test]
fn dll_flag_and_gui_subsystem() {
    let (_, info) = parse(Spec {
        subsystem: subsystem::WINDOWS_GUI,
        characteristics: EXE_CHARACTERISTICS | file_flags::DLL,
        ..EXE
    });
    assert!(info.is_dll());
    assert_eq!(info.characteristics, EXE_CHARACTERISTICS | file_flags::DLL);
    assert_eq!(info.subsystem, subsystem::WINDOWS_GUI);
    assert_eq!(info.subsystem_name(), "windows-gui");
}

#[test]
fn rva_to_file_offset_section_boundaries() {
    let (image, info) = parse(EXE);
    let data = image.bytes();

    // First byte of the section.
    assert_eq!(info.rva_to_file_offset(TEXT_RVA), Some(TEXT_FILE_OFFSET));
    assert_eq!(data[TEXT_FILE_OFFSET as usize], FILLER);

    // Inside: the entry point lands on the entry code.
    let entry = info.rva_to_file_offset(ENTRY_RVA).expect("entry is mapped");
    assert_eq!(entry, 0x210);
    let entry = entry as usize;
    assert_eq!(data[entry..entry + ENTRY_CODE.len()], ENTRY_CODE);

    // Last byte backed in memory (virtual size < raw size).
    let last = info
        .rva_to_file_offset(TEXT_RVA + TEXT_VIRTUAL_SIZE - 1)
        .expect("last byte is mapped");
    assert_eq!(last, TEXT_FILE_OFFSET + TEXT_VIRTUAL_SIZE - 1);
    assert_eq!(data[last as usize], LAST_BYTE);

    // One past the virtual size: raw padding is not part of the section.
    assert_eq!(info.rva_to_file_offset(TEXT_RVA + TEXT_VIRTUAL_SIZE), None);
    assert_eq!(info.rva_to_file_offset(TEXT_RVA + TEXT_FILE_SIZE - 1), None);
    assert_eq!(info.rva_to_file_offset(TEXT_RVA + TEXT_FILE_SIZE), None);

    // Outside every section.
    assert_eq!(info.rva_to_file_offset(0), None);
    assert_eq!(info.rva_to_file_offset(TEXT_RVA - 1), None);
    assert_eq!(info.rva_to_file_offset(u32::MAX), None);
}

#[test]
fn layout_offsets_match_fixture() {
    let image = Aligned::new(&build(EXE));
    let data = image.bytes();

    assert_eq!(
        layout::read_u32(data, layout::DOS_E_LFANEW),
        Some(E_LFANEW as u32)
    );
    assert_eq!(layout::file_header_offset(data), Some(FILE_HEADER_OFFSET));
    assert_eq!(layout::optional_header_offset(data), Some(OPT_OFFSET));
    // The offsets are of headers the file holds (#5710): cut anywhere before
    // the optional header ends, it has none.
    assert_eq!(layout::optional_header_offset(&data[..0x40]), None);
    assert_eq!(
        layout::optional_header_offset(&data[..SECTION_TABLE_OFFSET - 1]),
        None
    );
    assert_eq!(
        layout::optional_header_offset(&data[..SECTION_TABLE_OFFSET]),
        Some(OPT_OFFSET)
    );

    let fh = FILE_HEADER_OFFSET;
    assert_eq!(
        get_u16(data, fh + layout::FILE_HEADER_CHARACTERISTICS),
        EXE_CHARACTERISTICS
    );

    let opt = OPT_OFFSET;
    assert_eq!(
        layout::read_u32(data, opt + layout::OPT_ADDRESS_OF_ENTRY_POINT),
        Some(ENTRY_RVA)
    );
    assert_eq!(
        layout::read_u32(data, opt + layout::OPT_CHECKSUM),
        Some(CHECKSUM)
    );
    assert_eq!(
        get_u16(data, opt + layout::OPT_DLL_CHARACTERISTICS),
        DLL_CHARACTERISTICS
    );
    assert_eq!(
        layout::read_u32(data, opt + layout::OPT_NUMBER_OF_RVA_AND_SIZES),
        Some(NUM_DIRS)
    );

    let exception = layout::data_directory_offset(data, dir::EXCEPTION);
    assert_eq!(exception, Some(0xE0));
    let exception = 0xE0;
    assert_eq!(layout::read_u32(data, exception), Some(EXCEPTION_RVA));
    assert_eq!(layout::read_u32(data, exception + 4), Some(EXCEPTION_SIZE));
    assert_eq!(layout::data_directory_offset(data, 0), Some(0xC8));
    assert_eq!(layout::data_directory_offset(data, dir::IAT), Some(0x128));
    // The last directory ends exactly at the section table.
    assert_eq!(
        layout::data_directory_offset(data, NUM_DIRS as usize - 1),
        Some(SECTION_TABLE_OFFSET - layout::DATA_DIRECTORY_SIZE)
    );
    assert_eq!(layout::data_directory_offset(data, NUM_DIRS as usize), None);
}

#[test]
fn data_directory_offset_respects_directory_count() {
    let mut bytes = build(EXE);
    put_u32(&mut bytes, OPT_OFFSET + 108, 4);
    let image = Aligned::new(&bytes);
    let data = image.bytes();
    assert_eq!(
        layout::data_directory_offset(data, dir::EXCEPTION),
        Some(0xE0)
    );
    assert_eq!(layout::data_directory_offset(data, dir::BASERELOC), None);
}

#[test]
fn every_truncation_is_handled() {
    let image = Aligned::new(&build(EXE));
    let data = image.bytes();
    for len in 0..data.len() {
        let prefix = &data[..len];
        let result = std::panic::catch_unwind(|| ImageInfo::parse(prefix))
            .unwrap_or_else(|_| panic!("ImageInfo::parse panicked on a {len:#x}-byte prefix"));
        if let Ok(info) = result {
            assert!(
                len >= HEADERS_END,
                "{len:#x}-byte prefix cuts the headers but parsed"
            );
            assert_eq!(info.machine, MACHINE_AMD64);
            assert_eq!(info.entry_rva, ENTRY_RVA);
            assert_eq!(info.sections.len(), 1);
        }
    }
    ImageInfo::parse(data).expect("the full image parses");
}

fn reject(bytes: Vec<u8>) -> PeError {
    let image = Aligned::new(&bytes);
    ImageInfo::parse(image.bytes()).expect_err("image must be rejected")
}

#[test]
fn rejects_bad_dos_magic() {
    let mut bytes = build(EXE);
    bytes[0..2].copy_from_slice(b"ZM");
    assert!(matches!(reject(bytes), PeError::Malformed(_)));
}

#[test]
fn rejects_bad_pe_signature() {
    let mut bytes = build(EXE);
    bytes[E_LFANEW..E_LFANEW + 4].copy_from_slice(b"PX\0\0");
    assert!(matches!(reject(bytes), PeError::Malformed(_)));
}

#[test]
fn rejects_non_amd64_machine() {
    for machine in [0x014C, 0xAA64] {
        let err = reject(build(Spec { machine, ..EXE }));
        assert!(
            matches!(err, PeError::Unsupported(_)),
            "machine {machine:#06x}: {err:?}"
        );
    }
}

#[test]
fn rejects_pe32() {
    let err = reject(build(Spec {
        magic: 0x10B,
        ..EXE
    }));
    assert!(matches!(err, PeError::Unsupported(_)), "{err:?}");
}

/// The fixture means the same thing to `object` read directly.
#[test]
fn agrees_with_object_crate() {
    let (image, info) = parse(EXE);
    let file = PeFile64::parse(image.bytes()).expect("object parses the fixture");
    let nt = file.nt_headers();
    let opt = nt.optional_header();
    assert_eq!(nt.file_header().machine.get(LE).0, info.machine);
    assert_eq!(opt.subsystem().0, info.subsystem);
    assert_eq!(opt.address_of_entry_point(), info.entry_rva);
    assert_eq!(opt.size_of_image(), info.size_of_image);
    assert_eq!(opt.image_base(), info.image_base);
    assert_eq!(file.section_table().len(), info.sections.len());
    let section = file.section_table().iter().next().expect("one section");
    assert_eq!(section.virtual_address.get(LE), info.sections[0].rva);
    assert_eq!(
        section.pointer_to_raw_data.get(LE),
        info.sections[0].file_offset
    );
}

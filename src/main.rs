use std::{fs::File, path::PathBuf};

use anyhow::{Context, Result, bail, ensure};
use argh::FromArgs;
use enum_dispatch::enum_dispatch;
use goblin::{
    container::Endian,
    elf::{Elf, header},
};
use memmap2::Mmap;
use oci_spec::image::Arch;

// This is not a perfect mapping (yet)
// in particular, 64-bit variants of originally-32-bit architectures are not supported
fn arch(elf: &Elf) -> Result<Arch> {
    let arch = elf.header.e_machine;

    // TODO: or check for binary endianness??
    let endianness = elf
        .header
        .endianness()
        .context("Failed to determine endianness")?;

    Ok(match (arch, endianness) {
        (header::EM_386, _) => Arch::i386,

        // TODO: 32-bit pointer support
        (header::EM_X86_64, Endian::Little) => Arch::Amd64,

        (header::EM_ARM, Endian::Little) => Arch::ARM,
        (header::EM_ARM, Endian::Big) => Arch::ARMbe,

        (header::EM_AARCH64, Endian::Little) => Arch::ARM64,
        (header::EM_AARCH64, Endian::Big) => Arch::ARM64be,

        // TODO: 64 bit support, 32-bit pointer support
        (header::EM_MIPS, _) => Arch::Mips,
        (header::EM_MIPS_RS3_LE, _) => Arch::Mipsle,

        (header::EM_PPC, _) => Arch::PowerPC,
        (header::EM_PPC64, Endian::Big) => Arch::PowerPC64,
        (header::EM_PPC64, Endian::Little) => Arch::PowerPC64le,

        // TODO: 64 bit support
        (header::EM_S390, _) => Arch::s390,

        // TODO: 64 bit support
        (header::EM_RISCV, _) => Arch::RISCV,

        (header::EM_LOONGARCH, _) => Arch::LoongArch64,
        (other, _) => bail!("{other} is not a supported architecture"),
    })
}

#[derive(Default)]
struct WellKnownLibs {
    libc: bool,
    openssl: bool,
    sqlite: bool,
}

struct Libs<'a> {
    well_known: WellKnownLibs,
    other: Vec<&'a str>,
}

fn dynamic_libs<'a>(elf: &'a Elf) -> Option<Libs<'a>> {
    let linked = elf.dynamic.as_ref()?.get_libraries(&elf.strtab);

    let mut well_known = WellKnownLibs::default();
    let mut other = Vec::with_capacity(linked.len());

    for lib in linked {
        match lib {
            "libc" => well_known.libc = true,
            "libopenssl" => well_known.openssl = true,
            "libsqlite" => well_known.sqlite = true,
            other_lib => other.push(other_lib),
        }
    }

    Some(Libs { well_known, other })
}

#[derive(FromArgs)]
/// DKRZ - Package a binary as a container image
struct Args {
    /// path to an executable
    #[argh(positional)]
    path: PathBuf,

    #[argh(subcommand)]
    command: Commands,
}

#[derive(FromArgs)]
#[argh(subcommand)]
#[enum_dispatch(Command)]
enum Commands {
    Export(Export),
    Push(Push),
}

#[enum_dispatch]
trait Command {
    fn run(self) -> Result<()>;
}

#[derive(FromArgs)]
#[argh(subcommand, name = "export")]
/// export as an oci-layout bundle
struct Export {
    /// path for the export directory
    #[argh(option)]
    destination: PathBuf,
}

impl Command for Export {
    fn run(self) -> Result<()> {
        todo!()
    }
}

#[derive(FromArgs)]
#[argh(subcommand, name = "push")]
/// push to a registry
struct Push {
    /// TODO
    #[argh(option)]
    destination: String,
}

impl Command for Push {
    fn run(self) -> Result<()> {
        todo!()
    }
}

fn main() -> Result<()> {
    let args: Args = argh::from_env();
    let path = args.path;

    let file = File::open(&path).with_context(|| format!("Failed to open {path:?}"))?;
    let bytes = unsafe { Mmap::map(&file) }.context("Failed to mmap file")?;

    let elf = Elf::parse(&bytes).context("Failed to parse executable")?;
    let arch = arch(&elf).context("Failed to determine architecture")?;

    if let Some(libs) = dynamic_libs(&elf) {
        ensure!(
            libs.other.is_empty(),
            "The provided binary dynamically links against unsupported libraries: {:#?}",
            libs.other
        );
        // Add layers here
    }

    args.command.run()
}

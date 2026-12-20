"""Read-only view of a PIE ELF: virtual addresses, file bytes and R_X86_64_RELATIVE pointers.

Static Rust data in a PIE binary holds its pointers as relocations: the file bytes are zero and
the relocation's addend is the target address. `ElfMap.ptr` resolves a pointer slot either way.
"""
import struct

from elftools.elf.elffile import ELFFile
from elftools.elf.relocation import RelocationSection

R_X86_64_RELATIVE = 8


class ElfMap:
    def __init__(self, path):
        with open(path, "rb") as handle:
            self.data = handle.read()
        with open(path, "rb") as handle:
            elf = ELFFile(handle)
            self.segments = [
                (seg["p_vaddr"], seg["p_offset"], seg["p_filesz"], seg["p_memsz"])
                for seg in elf.iter_segments()
                if seg["p_type"] == "PT_LOAD"
            ]
            self.relocs = {}
            for section in elf.iter_sections():
                if isinstance(section, RelocationSection) and section.name == ".rela.dyn":
                    for reloc in section.iter_relocations():
                        if reloc["r_info_type"] == R_X86_64_RELATIVE:
                            self.relocs[reloc["r_offset"]] = reloc["r_addend"]
        self.by_target = {}
        for slot, target in self.relocs.items():
            self.by_target.setdefault(target, []).append(slot)

    def offset(self, address):
        for vaddr, offset, filesz, _ in self.segments:
            if vaddr <= address < vaddr + filesz:
                return offset + address - vaddr
        return None

    def address(self, offset):
        for vaddr, seg_offset, filesz, _ in self.segments:
            if seg_offset <= offset < seg_offset + filesz:
                return vaddr + offset - seg_offset
        return None

    def u64(self, address):
        return struct.unpack_from("<Q", self.data, self.offset(address))[0]

    def u32(self, address):
        return struct.unpack_from("<I", self.data, self.offset(address))[0]

    def i32(self, address):
        return struct.unpack_from("<i", self.data, self.offset(address))[0]

    def u16(self, address):
        return struct.unpack_from("<H", self.data, self.offset(address))[0]

    def u8(self, address):
        return self.data[self.offset(address)]

    def ptr(self, address):
        """The pointer stored at `address`: its relocation target, or the raw word."""
        if address in self.relocs:
            return self.relocs[address]
        return self.u64(address)

    def is_ptr(self, address):
        return address in self.relocs

    def bytes_at(self, address, length):
        start = self.offset(address)
        return self.data[start:start + length]

    def text(self, address, length):
        return self.bytes_at(address, length).decode("utf-8")

"""PlatformIO post script: bootloader for boards with an XMC XM25QH128A flash.

Some ESP32-S3 boards (clones sold as "N16R8") carry an XMC XM25QH128A flash,
JEDEC ID 20 70 18. The ESP-IDF bootloader sees XMC's vendor code 0x20, runs
the startup flow meant for the XM25QHxxC series and then only accepts the C
series IDs (20 40 xx, 20 41 xx, 20 50 xx). For the A series it logs
"XMC flash startup fail" and reboots forever, so no firmware ever starts.

This script takes the framework's prebuilt bootloader ELF, makes
bootloader_flash_xmc_startup() return ESP_OK right away and swaps the
resulting image into the upload. Nothing else in the bootloader changes. The
C-series recovery flow is skipped too, so use this environment only for
boards with the A-series chip (docs/DECISIONS.md).
"""

import os
import struct

Import("env")  # noqa: F821 (provided by PlatformIO)

SYMBOL = b"bootloader_flash_xmc_startup"
# Written right after the function's `entry` instruction:
#   movi.n a2, 0   (return value ESP_OK)
#   retw.n
PATCH = bytes([0x0C, 0x02, 0x1D, 0xF0])
ENTRY_OPCODE = 0x36  # first byte of Xtensa `entry a1, N`


def symbol_file_offset(data, name):
    """File offset of a function symbol in a little-endian ELF32 file."""
    if data[:4] != b"\x7fELF" or data[4] != 1 or data[5] != 1:
        raise ValueError("not a little-endian ELF32 file")
    shoff = struct.unpack_from("<I", data, 0x20)[0]
    shentsize, shnum = struct.unpack_from("<HH", data, 0x2E)
    sections = [struct.unpack_from("<10I", data, shoff + i * shentsize) for i in range(shnum)]
    for sh in sections:
        if sh[1] != 2:  # SHT_SYMTAB
            continue
        strtab = sections[sh[6]]
        for i in range(sh[5] // 16):
            st_name, st_value, _, _, _, st_shndx = struct.unpack_from("<IIIBBH", data, sh[4] + i * 16)
            start = strtab[4] + st_name
            if data[start:data.index(b"\0", start)] == name:
                section = sections[st_shndx]
                return section[4] + (st_value - section[3])
    raise ValueError("symbol %s not found" % name.decode())


def patch_elf(target, source, env):
    data = bytearray(open(str(source[0]), "rb").read())
    offset = symbol_file_offset(data, SYMBOL)
    if data[offset] != ENTRY_OPCODE:
        # The framework changed: refuse instead of patching the wrong bytes
        raise ValueError("unexpected code at %s, bootloader not patched" % SYMBOL.decode())
    data[offset + 3 : offset + 3 + len(PATCH)] = PATCH
    with open(str(target[0]), "wb") as f:
        f.write(data)


board = env.BoardConfig()
mcu = board.get("build.mcu", "esp32s3")
libs_dir = env.PioPlatform().get_package_dir("framework-arduinoespressif32-%s-libs" % mcu)
source_elf = os.path.join(
    libs_dir,
    "bin",
    env.subst("bootloader_${__get_board_boot_mode(__env__)}_${__get_board_f_flash(__env__)}.elf"),
)

patched_elf = env.Command(
    os.path.join("$BUILD_DIR", "bootloader_xmc_a.elf"),
    source_elf,
    env.VerboseAction(patch_elf, "Patching bootloader for XMC XM25QH128A flash"),
)
patched_bin = env.Command(
    os.path.join("$BUILD_DIR", "bootloader_xmc_a.bin"),
    patched_elf,
    env.VerboseAction(
        " ".join(
            [
                '"$OBJCOPY"',
                "--chip", mcu,
                "elf2image",
                "--flash-mode", "${__get_board_flash_mode(__env__)}",
                "--flash-freq", "${__get_board_f_flash(__env__)}",
                "--flash-size", board.get("upload.flash_size", "4MB"),
                "-o", "$TARGET",
                "$SOURCE",
            ]
        ),
        "Building $TARGET",
    ),
)
env.Depends("$BUILD_DIR/$PROGNAME$PROGSUFFIX", patched_bin)

# Swap the standard bootloader for the patched one in the image list and in
# the upload command, which main.py has already put together.
original = None
images = []
for offset, path in env.get("FLASH_EXTRA_IMAGES", []):
    if os.path.basename(env.subst(path)) == "bootloader.bin":
        original = env.subst(path)
        path = str(patched_bin[0])
    images.append((offset, path))
if original is None:
    raise ValueError("standard bootloader not found in FLASH_EXTRA_IMAGES")
env.Replace(FLASH_EXTRA_IMAGES=images)
env.Replace(UPLOADERFLAGS=[str(patched_bin[0]) if env.subst(str(flag)) == original else flag
                           for flag in env.get("UPLOADERFLAGS", [])])

ENTRY(reset_handler)
MEMORY { FLASH (rx) : ORIGIN = 0x26000, LENGTH = 0x86000
 RAM (rwx) : ORIGIN = 0x20000000, LENGTH = 256K }
SECTIONS {
.vectors : { KEEP(*(.vectors)) } > FLASH
.text : { *(.text*) *(.rodata*) } > FLASH
.data : ALIGN(4) { _sdata = .; *(.data*) . = ALIGN(4); _edata = .; } > RAM AT> FLASH
_sidata = LOADADDR(.data);
.bss (NOLOAD) : ALIGN(4) { _sbss = .; *(.bss*) *(COMMON) . = ALIGN(4); _ebss = .; } > RAM
/DISCARD/ : { *(.ARM.exidx*) *(.ARM.extab*) }
}

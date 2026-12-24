SECTIONS
{
  .rodata.eadk_app_name : { *(.rodata.eadk_app_name) }
  .rodata.eadk_api_level : { *(.rodata.eadk_api_level) }
  .rodata.eadk_app_icon : { *(.rodata.eadk_app_icon) }
  .text : { *(EXCLUDE_FILE(*compiler_builtins*) .text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
  /DISCARD/ : { *(.llvmbc .llvmcmd .debug_* .comment .ARM.exidx* .ARM.extab*) }
}

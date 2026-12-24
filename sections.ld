/* Édition de liens relogeable : un seul bloc de code et un seul de constantes, au
   lieu d'un nom et d'un index par fonction (0,1 Mo de moins).

   Les sections `eadk` restent à part, car nwlink les cherche par leur nom, ainsi que
   compiler_builtins, dont nwlink retire lui-même les fonctions inutiles. */
SECTIONS
{
  .rodata.eadk_app_name : { *(.rodata.eadk_app_name) }
  .rodata.eadk_api_level : { *(.rodata.eadk_api_level) }
  .rodata.eadk_app_icon : { *(.rodata.eadk_app_icon) }
  /DISCARD/ : {
    /* Débogage, bitcode et tables d'exceptions. */
    *(.llvmbc .llvmcmd .debug_* .comment .ARM.exidx* .ARM.extab*)
    /* Calculs en f16, f32 et f128 logiciels, jamais appelés. Si l'un le devenait,
       nwlink refuserait le fichier. */
    *compiler_builtins*(.text.*___???[hst]f3)
  }
  .text : { *(EXCLUDE_FILE(*compiler_builtins*) .text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
}

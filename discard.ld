/* Le .nwa n'a pas besoin des informations de débogage ni du bitcode que
   l'édition de liens relogeable garde : 0,4 Mo de moins. */
SECTIONS
{
  /DISCARD/ : { *(.llvmbc .llvmcmd .debug_* .comment) }
}

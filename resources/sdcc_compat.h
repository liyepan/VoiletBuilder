/* VoiletBuilder compatibility header for SDCC 8051 extensions.
 * Force-included when clangd reads an SDCC project, so clang can parse
 * SDCC keywords it does not know. Not used by SDCC itself.
 */
#ifndef VOILET_SDCC_COMPAT_H
#define VOILET_SDCC_COMPAT_H

#define __data
#define __idata
#define __xdata
#define __pdata
#define __code const
#define __near
#define __far
#define __reentrant
#define __naked
#define __critical
#define __banked
#define __nonbanked
#define __flash
#define __sfr volatile unsigned char
#define __sfr16 volatile unsigned int
#define __sfr32 volatile unsigned long
#define __sbit volatile unsigned char
#define __bit unsigned char
#define __at(addr)
#define __interrupt(n)
#define __using(n)
#define __trap
#define __z88dk_fastcall
#define __z88dk_callee
#define __sdcccall(n)
#define __preserves_regs(...)
#define __asm
#define __endasm
#define sfr __sfr
#define sbit __sbit
#define bit __bit
#define data __data
#define idata __idata
#define xdata __xdata
#define pdata __pdata
#define code __code

#endif

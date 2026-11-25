/*
** TimeStack: builds SQLite3 Multiple Ciphers (vendor/sqlite3mc).
**
** clang-cl from clang 14 (the Windows build) declares the AVX and AES
** intrinsics in <immintrin.h> only when the whole build targets those CPU
** features. sqlite3mc compiles its SIMD code with per-function targets and
** picks it at run time after checking the CPU, so the features are marked
** present only while the header is read, then cleared again: no code outside
** those functions uses them, and older CPUs take the portable code.
*/
#if defined(__clang__) && defined(_MSC_VER) && (defined(_M_X64) || defined(_M_IX86))
#  ifndef __SSE3__
#    define __SSE3__ 1
#    define TIMESTACK_UNDEF_SSE3
#  endif
#  ifndef __SSSE3__
#    define __SSSE3__ 1
#    define TIMESTACK_UNDEF_SSSE3
#  endif
#  ifndef __SSE4_1__
#    define __SSE4_1__ 1
#    define TIMESTACK_UNDEF_SSE4_1
#  endif
#  ifndef __SSE4_2__
#    define __SSE4_2__ 1
#    define TIMESTACK_UNDEF_SSE4_2
#  endif
#  ifndef __AES__
#    define __AES__ 1
#    define TIMESTACK_UNDEF_AES
#  endif
#  ifndef __PCLMUL__
#    define __PCLMUL__ 1
#    define TIMESTACK_UNDEF_PCLMUL
#  endif
#  ifndef __AVX__
#    define __AVX__ 1
#    define TIMESTACK_UNDEF_AVX
#  endif
#  ifndef __AVX2__
#    define __AVX2__ 1
#    define TIMESTACK_UNDEF_AVX2
#  endif
#  ifndef __AVX512F__
#    define __AVX512F__ 1
#    define TIMESTACK_UNDEF_AVX512F
#  endif
#  ifndef __AVX512VL__
#    define __AVX512VL__ 1
#    define TIMESTACK_UNDEF_AVX512VL
#  endif
#  ifndef __AVX512BW__
#    define __AVX512BW__ 1
#    define TIMESTACK_UNDEF_AVX512BW
#  endif
#  ifndef __AVX512DQ__
#    define __AVX512DQ__ 1
#    define TIMESTACK_UNDEF_AVX512DQ
#  endif
#  ifndef __VAES__
#    define __VAES__ 1
#    define TIMESTACK_UNDEF_VAES
#  endif
#  ifndef __VPCLMULQDQ__
#    define __VPCLMULQDQ__ 1
#    define TIMESTACK_UNDEF_VPCLMULQDQ
#  endif
#  ifndef __POPCNT__
#    define __POPCNT__ 1
#    define TIMESTACK_UNDEF_POPCNT
#  endif
#  include <immintrin.h>
#  include <wmmintrin.h>
#  ifdef TIMESTACK_UNDEF_SSE3
#    undef __SSE3__
#    undef TIMESTACK_UNDEF_SSE3
#  endif
#  ifdef TIMESTACK_UNDEF_SSSE3
#    undef __SSSE3__
#    undef TIMESTACK_UNDEF_SSSE3
#  endif
#  ifdef TIMESTACK_UNDEF_SSE4_1
#    undef __SSE4_1__
#    undef TIMESTACK_UNDEF_SSE4_1
#  endif
#  ifdef TIMESTACK_UNDEF_SSE4_2
#    undef __SSE4_2__
#    undef TIMESTACK_UNDEF_SSE4_2
#  endif
#  ifdef TIMESTACK_UNDEF_AES
#    undef __AES__
#    undef TIMESTACK_UNDEF_AES
#  endif
#  ifdef TIMESTACK_UNDEF_PCLMUL
#    undef __PCLMUL__
#    undef TIMESTACK_UNDEF_PCLMUL
#  endif
#  ifdef TIMESTACK_UNDEF_AVX
#    undef __AVX__
#    undef TIMESTACK_UNDEF_AVX
#  endif
#  ifdef TIMESTACK_UNDEF_AVX2
#    undef __AVX2__
#    undef TIMESTACK_UNDEF_AVX2
#  endif
#  ifdef TIMESTACK_UNDEF_AVX512F
#    undef __AVX512F__
#    undef TIMESTACK_UNDEF_AVX512F
#  endif
#  ifdef TIMESTACK_UNDEF_AVX512VL
#    undef __AVX512VL__
#    undef TIMESTACK_UNDEF_AVX512VL
#  endif
#  ifdef TIMESTACK_UNDEF_AVX512BW
#    undef __AVX512BW__
#    undef TIMESTACK_UNDEF_AVX512BW
#  endif
#  ifdef TIMESTACK_UNDEF_AVX512DQ
#    undef __AVX512DQ__
#    undef TIMESTACK_UNDEF_AVX512DQ
#  endif
#  ifdef TIMESTACK_UNDEF_VAES
#    undef __VAES__
#    undef TIMESTACK_UNDEF_VAES
#  endif
#  ifdef TIMESTACK_UNDEF_VPCLMULQDQ
#    undef __VPCLMULQDQ__
#    undef TIMESTACK_UNDEF_VPCLMULQDQ
#  endif
#  ifdef TIMESTACK_UNDEF_POPCNT
#    undef __POPCNT__
#    undef TIMESTACK_UNDEF_POPCNT
#  endif
#endif

/*
** clang-cl has 128-bit integers and defines _MSC_VER, so sqlite3mc's Poly1305
** takes neither its MSVC path nor its 128-bit one for these helpers; give it
** the 128-bit ones (the same as on Linux and macOS).
*/
#if defined(__clang__) && defined(_MSC_VER) && defined(__SIZEOF_INT128__)
#  define SODIUM_MUL(out, x, y) out = ((uint128_t) x * y)
#  define SODIUM_ADD(out, in) out += in
#  define SODIUM_ADDLO(out, in) out += in
#  define SODIUM_SHR(in, shift) (unsigned long long) (in >> (shift))
#  define SODIUM_LO(in) (unsigned long long) (in)
#endif

#include "sqlite3mc_amalgamation.c"

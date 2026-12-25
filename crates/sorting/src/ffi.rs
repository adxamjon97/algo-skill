//! C, C++ and x86-64 assembly versions, called through the C ABI.

mod sys {
    extern "C" {
        pub fn c_insertion(a: *mut u32, n: usize);
        pub fn c_quicksort(a: *mut u32, n: usize);
        pub fn c_radix(a: *mut u32, n: usize);
        pub fn c_qsort(a: *mut u32, n: usize);
        pub fn cpp_std_sort(a: *mut u32, n: usize);
        pub fn cpp_stable_sort(a: *mut u32, n: usize);
        pub fn c_sort3(p: *mut u32);
    }
}

macro_rules! wrap {
    ($($name:ident => $sym:ident),* $(,)?) => {$(
        pub fn $name(a: &mut [u32]) {
            // SAFETY: the C side reads and writes exactly `len` elements of the slice.
            unsafe { sys::$sym(a.as_mut_ptr(), a.len()) }
        }
    )*};
}

wrap! {
    c_insertion => c_insertion,
    c_quicksort => c_quicksort,
    c_radix => c_radix,
    c_qsort => c_qsort,
    cpp_std_sort => cpp_std_sort,
    cpp_stable_sort => cpp_stable_sort,
}

pub fn c_sort3_net(p: &mut [u32; 3]) {
    // SAFETY: exactly 3 elements.
    unsafe { sys::c_sort3(p.as_mut_ptr()) }
}

// Hand-written sort of 3 unsigned ints with conditional moves and no branches, in the spirit of
// AlphaDev (Mankowitz et al., Nature 2023), whose sort3/sort5 kernels were merged into LLVM libc++.
// Three compare-exchange steps (0,1), (1,2), (0,1); each is cmp + 2×cmova through a scratch register.
std::arch::global_asm!(
    ".globl lab_sort3_asm",
    "lab_sort3_asm:",
    "mov eax, dword ptr [rdi]",
    "mov ecx, dword ptr [rdi + 4]",
    "mov edx, dword ptr [rdi + 8]",
    "mov r8d, eax",
    "cmp eax, ecx",
    "cmova eax, ecx",
    "cmova ecx, r8d",
    "mov r8d, ecx",
    "cmp ecx, edx",
    "cmova ecx, edx",
    "cmova edx, r8d",
    "mov r8d, eax",
    "cmp eax, ecx",
    "cmova eax, ecx",
    "cmova ecx, r8d",
    "mov dword ptr [rdi], eax",
    "mov dword ptr [rdi + 4], ecx",
    "mov dword ptr [rdi + 8], edx",
    "ret",
);

extern "sysv64" {
    fn lab_sort3_asm(p: *mut u32);
}

pub fn asm_sort3(p: &mut [u32; 3]) {
    // SAFETY: the asm reads and writes exactly 3 u32 at p and clobbers only caller-saved eax, ecx, edx, r8.
    unsafe { lab_sort3_asm(p.as_mut_ptr()) }
}

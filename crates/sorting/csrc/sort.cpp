// algo-skill: C++ standard library sorts as a reference point (introsort and merge sort).
#include <algorithm>
#include <cstddef>
#include <cstdint>

extern "C" void cpp_std_sort(uint32_t *a, size_t n) { std::sort(a, a + n); }
extern "C" void cpp_stable_sort(uint32_t *a, size_t n) { std::stable_sort(a, a + n); }

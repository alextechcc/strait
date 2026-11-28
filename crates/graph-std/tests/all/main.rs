//! The stores of `graph-std`, as one test binary: they agree with the definitions they
//! keep, take memory from the allocator they are given, and build without `std`.
mod alloc;
mod lists;
mod maps;
mod no_std;
mod structs;

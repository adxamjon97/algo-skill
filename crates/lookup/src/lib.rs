//! Stage 16 of algo-skill: finding a record by key when the data is not one static sorted array.
//!
//! - [`tree`]: ordered sets with a *random* shape (treap, random root) against a plain search tree.
//! - [`hash`]: open addressing with a random seed, batched lookups, and why a fixed hash can be attacked.
//! - [`group`]: counting by key on several threads.
//! - [`field`]: taking one field out of a text record, and finding a record in a big text.

pub mod field;
pub mod group;
pub mod hash;
pub mod tree;

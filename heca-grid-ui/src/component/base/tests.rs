//! The size of what every widget holds.

use super::Base;

/// A widget moves through every builder of its expression; in an unoptimised build each move takes
/// a fresh place on the stack. A widget that carried its whole state by value made one long page
/// expression need more stack than a test thread has.
#[test]
fn a_base_is_one_pointer_wide_however_many_fields_it_has() {
    assert_eq!(std::mem::size_of::<Base>(), std::mem::size_of::<usize>());
}

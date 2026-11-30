//! The property selection of `devobject.c`: `select_property` and `select_properties`.
//!
//! After the filters are evaluated, `enum_dev_objects_device_interface` shrinks the
//! property list of an object to the keys the caller asked for. That step reads no
//! registry, so it is ported here. The `copy_*` helpers that fill the list are not.

use crate::{comp_key_eq, CompKey, Property};

/// `select_properties`: the properties whose keys are in `keys`, in the order of `keys`.
///
/// Each requested key takes the first property at or after the selected prefix that
/// has an equal key. A key with no such property contributes nothing. A key requested
/// twice takes two distinct properties when both exist. Which duplicate a request takes
/// depends on the swaps, not only on the order of `props`.
///
/// `props` is not changed. The C body permutes it in place and frees the buffers of the
/// properties it drops, so the port returns the selection instead.
pub fn select_properties<'a>(keys: &[CompKey], props: &[Property<'a>]) -> Vec<Property<'a>> {
    let mut working = props.to_vec();
    let mut selected = 0;
    for key in keys {
        if let Some(index) =
            (selected..working.len()).find(|&i| comp_key_eq(&working[i].comp_key, key))
        {
            // Swapping moves the unselected element at `selected` to `index`, as the C
            // body does. That reorders the tail, which decides what a later request finds.
            working.swap(selected, index);
            selected += 1;
        }
    }
    working.truncate(selected);
    working
}

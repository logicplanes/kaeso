use uuid::Uuid;

// Picked at random once; another one would start every counter of every file afresh.
const NAMESPACE: Uuid = Uuid::from_u128(0x5d0c_1b7e_93f4_4a26_8e61_c7a2_0f3b_d984);

/// The id of what a file calls `name`: the same at every start, so counters go on after an edit.
pub(crate) fn of(kind: &str, name: &str) -> Uuid {
    Uuid::new_v5(&NAMESPACE, format!("{kind}/{name}").as_bytes())
}

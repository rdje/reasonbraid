answers: can a tagged serde unit variant ignore fields despite deny_unknown_fields; how do I keep zero-field tagged states closed; why test each enum variant rather than only its populated shape

# Test closed fields on zero-field tagged variants

- **Type:** `knowledge`
- **Date:** `2026-10-30`
- **Owner / source:** `PEER-COLLAB.4.4.2.3.2`, REASONBRAID-REPAIR-1068

A closed object contract needs an actual refusal control for every representation.
An enum-wide attribute and a strict populated variant do not prove that a
zero-field variant rejects unknown fields.

With this repository's locked Serde implementation, the first prepared handling
model used an internally tagged unit variant:

```rust
#[derive(serde::Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
enum Example {
    Reserved,
}
```

The selected control found that
`{"state":"reserved","reservation_id":"caller chosen"}` was accepted. No
active channel used this model. The fix uses `Reserved {}` and the other
zero-field struct variants, preserving `{"state":"reserved"}` while refusing
extra fields. The same original control now passes for every state, including
the populated no-reply variant. The owning leaf retains both actual results.

Keep the boundary control against the product representation; do not rely on a
framework attribute as evidence. Reverify with:

```bash
python3 -B scripts/project_env.py cargo test --locked -p reasonbraid-core --lib mailbox::handling::tests::persisted_state_and_named_no_reply_reasons_are_closed_data_not_wire_permits -- --exact
```

This proves the prepared state parser's field contract. It does not authenticate
a state, authorize a transition or qualify a live mailbox endpoint. A dependency
update needs its own controls; the observed unit-variant behavior is not a
promise about every Serde version or tagging strategy.

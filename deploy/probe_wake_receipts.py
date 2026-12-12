"""Read exact wake settlements from a disposable native harness fixture."""

from hashlib import sha256
import json


def codex_settled_messages(state, session):
    scope = sha256(json.dumps(["codex", session], separators=(",", ":")).encode()).hexdigest()
    indexes = list(state.glob(f"listeners/*/wake-receipts/{scope}/settled-index/state.json"))
    if len(indexes) != 1:
        raise RuntimeError("The Codex fixture thread did not have one settlement index")
    return set(json.loads(indexes[0].read_text(encoding="utf-8"))["entries"])


def settled_wake_receipt(scope, state, message_id, receipt_id=None):
    if state["pending"] is not None:
        return False
    if state.get("version") != 2:
        return any(receipt["message_id"] == message_id and (receipt_id is None or receipt["id"] == receipt_id)
                   for receipt in state["settled"])

    leaf = scope / "settled-v2/messages"
    for component in (*sha256(message_id.encode()).digest(), None):
        try:
            node = json.loads((leaf / "state.json").read_text())
        except FileNotFoundError:
            return False
        if node != "branch":
            receipt = node["entries"].get(message_id)
            return (receipt is not None and receipt["message_id"] == message_id
                    and (receipt_id is None or receipt["id"] == receipt_id))
        if component is None:
            raise RuntimeError("The fixture wake receipt index exceeded the key depth")
        leaf /= f"{component:02x}"

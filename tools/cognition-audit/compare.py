"""Check the regression contract against paired outputs of the audit binary."""
import json
import sys
from pathlib import Path

before, after = [json.loads(Path(path).read_text()) for path in sys.argv[1:]]
collision = "06_memory_dedup_identity_collision"
pruning = "07_negative_experience_pruning"
rehab = "19_rehabilitation"
assert len(before[collision]["output_entries"]) == 1
assert [(m["related_id"], m["emotion"], m["tick_formed"])
        for m in after[collision]["output_entries"]] == [
            ("person-a", -2, 10), ("person-b", 3, 20)]
assert not before[pruning]["negative_row_retained"]
assert after[pruning]["negative_row_retained"]
assert after[pruning]["choices_after"] == after[pruning]["choices_before"]
assert after[pruning]["rows_after"] == before[pruning]["rows_after"] == 80
assert after[rehab]["after_prune_good"] == before[rehab]["after_prune_good"]
assert 0 < after[rehab]["after_prune_bad"]["12"] < after[rehab]["after_30_successes"]["12"]
for key in ("01_personality_choice_curiosity", "02_different_experiences", "03_learning_rates"):
    assert before[key] == after[key], key
print("Memory identity, signed retention, exploration and relearning checks passed.")

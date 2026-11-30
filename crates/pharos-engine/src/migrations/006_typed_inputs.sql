-- Values the user typed into a placement (set_placement_inputs), kept apart from the
-- manifest-style template values in `inputs` that Customize copies (D-046).
ALTER TABLE placements ADD COLUMN typed_inputs TEXT NOT NULL DEFAULT '{}';

-- An entry can be in between two types, or a mix of them. The lower type is always in
-- bristol_type, so the same pair is never stored in two ways.
ALTER TABLE stool_entries ADD COLUMN bristol_type_2 INTEGER
    CHECK (bristol_type_2 IS NULL
           OR (bristol_type_2 BETWEEN 1 AND 7 AND bristol_type_2 > bristol_type));

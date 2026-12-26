# Changelog

## 0.3.0

- `nerve` now finds every shared group (it stopped at four tests and reported holes that were not there). It returns a `Result`.
- `add_simplex` and `from_traces` return a `Result`, store each face once and have size limits. Before, a trace of a dozen services could run for hours.
- Betti numbers and the persistence diagram come from one reduction; loops now appear in the diagram.
- `CathedralProbe::connect` returns a `Result` and refuses unknown names, self loops and bad weights. Eigenvalues are now accurate. `fiedler_value` returns an `Option`. `cheeger_constant` is replaced by `cheeger_lower_bound`, which is what it computed (before clamping).
- Nothing checked is not a pass: `is_clean`, `is_sound`, `is_conserved` are false, and `clean_ratio` and `negative_space_ratio` are NaN. Two old tests asserted the opposite and were corrected. Ten tests of removed private helpers were removed.
- `ConservationChecker::update` returns whether the name was registered.
- A saved complex and an infinite persistence death now load again.
- Source files that were never compiled are left out of the package.

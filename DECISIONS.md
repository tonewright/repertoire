# Decisions

| Decision | Evidence |
| --- | --- |
| [Read each file independently](docs/DESIGN.md#1-read-each-file-independently) | [Mixed versions](cases/inspection.tsv) |
| [Keep observations immutable](docs/DESIGN.md#2-keep-observations-immutable) | [Concurrent changes and identity](tests/inspection.rs) |
| [Preserve historical comparisons](docs/DESIGN.md#3-preserve-historical-comparisons) | [Stamp tests](tests/stamp.rs) |
| [Separate discovery from storage](docs/DESIGN.md#4-separate-discovery-from-storage) | [Directory adapter](src/inspection/directory.rs) |
| [Select inputs before discovery](docs/DESIGN.md#5-select-inputs-before-discovery) | [Read sets and coverage](tests/inspection.rs) |
| [Bound work inside one observation](docs/DESIGN.md#6-bound-work-inside-one-observation) | [Wide walks, verification and cancellation](tests/discovery.rs) |
| [Identify a mod apart from validating it](docs/DESIGN.md#7-identify-a-mod-apart-from-validating-it) | [Headers of unusable descriptions](tests/inspection.rs) |

See the [API guide](API.md) and [inspection rules](docs/INSPECTION.md) for caller responsibilities.

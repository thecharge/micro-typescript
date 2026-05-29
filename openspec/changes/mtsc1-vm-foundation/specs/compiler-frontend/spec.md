## ADDED Requirements

### Requirement: Bounded compile-time memory via a sliding window
The front-end SHALL convert TypeScript source to IR without ever holding the whole AST in memory. At most one compilation-unit window of AST (the smallest independently checkable/lowerable region — a top-level statement or a function/class body) SHALL be live at a time; once lowered to IR its AST nodes SHALL be dropped and their arena reset.

#### Scenario: AST does not escape the window
- **WHEN** a compilation-unit window is lowered to IR
- **THEN** its AST nodes are freed and the front-end output is IR, not AST

#### Scenario: Program larger than RAM compiles
- **WHEN** the total program is larger than available working memory but each unit fits the window
- **THEN** compilation proceeds unit-by-unit without materializing the whole AST

### Requirement: Streaming lexer with interning
The lexer SHALL be streaming and pull-based with a fixed O(1) lookahead ring sufficient for maximal TypeScript lexical lookahead (e.g. `<` type-args vs less-than, regex vs division, `?.` vs `?`). Tokens SHALL carry `(kind, span, intern_id)`; identifier and string text SHALL be interned into a string table indexed by 32-bit id and never copied into the AST.

#### Scenario: Lexer state is O(1)
- **WHEN** the lexer advances through a large source
- **THEN** its retained state remains bounded and it does not hold source behind the lookahead window

### Requirement: Closed-subtree parser with bounded window
The parser SHALL be recursive-descent with operator-precedence expression parsing and SHALL emit closed subtrees (a node is emitted only once all its children are parsed). The window buffer SHALL be sized by nesting depth bounded by a configurable `MAX_NEST` (default 64); exceeding it SHALL be a clean compile error, not an OOM. Error recovery SHALL be panic-mode to the next statement boundary.

#### Scenario: Excessive nesting fails cleanly
- **WHEN** source nesting depth exceeds `MAX_NEST`
- **THEN** the compiler reports a clean compile error rather than running out of memory

#### Scenario: Syntax error recovers at statement boundary
- **WHEN** a syntax error occurs
- **THEN** the current window is freed and parsing resumes at the next statement boundary without re-parsing the whole file

### Requirement: Persistent symbol and intern tables
Two stores SHALL survive across windows: a symbol/declaration table (names, resolved types erased to layout, scope links, and a stable slot id per exported/forward-referenced binding) and the string intern table. All other state SHALL be window-local and freed. Cross-window name references SHALL resolve through the symbol table by id; forward references SHALL emit a relocation against the callee's slot id.

#### Scenario: Cross-window reference resolves by id
- **WHEN** a window references a name declared in an earlier window
- **THEN** resolution goes through the symbol table by id without keeping the earlier window's AST live

### Requirement: Typechecker integration and lowering to layouts
Type checking SHALL run on the live window against the persistent symbol table, recording each declaration's public type when its window closes. After checking, types SHALL be lowered to layouts (field order, field count, per-field representation tag). Generic types SHALL be erased to their layout, with element representation specialized only when monomorphization is proven safe.

#### Scenario: Layout drives monomorphic field access
- **WHEN** a property access targets an object of a recognized layout
- **THEN** the front-end records the field slot so the optimizer can emit a monomorphic field access

#### Scenario: Inferred return type used by a later caller
- **WHEN** a function's inferred return type is needed by a caller in a later window
- **THEN** it is resolved through the symbol table where the public type was recorded at window close

# ts-strings Specification

## Purpose
TBD - created by archiving change full-hal-and-docs. Update Purpose after archive.
## Requirements
### Requirement: String values and printing
The dialect SHALL support string literals as values; `console.log` SHALL print a
string's text (not an object placeholder).

#### Scenario: Print a string literal
- **WHEN** source runs `console.log("hello")`
- **THEN** the console output is `hello`

### Requirement: String concatenation with coercion
The `+` operator SHALL concatenate when either operand is a string, coercing
numbers and booleans to their textual form.

#### Scenario: Concatenate string and number
- **WHEN** source runs `console.log("duty=" + 512)`
- **THEN** the console output is `duty=512`


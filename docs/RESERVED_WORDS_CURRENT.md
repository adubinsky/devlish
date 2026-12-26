# Devlish Reserved Words (Current)

Last reviewed: 2026-10-09
Status: Historical Ruby vocabulary with current Rust syntax guidance.

The tables below preserve the legacy Ruby semantic and keyword-ignore
vocabularies. They are not a canonical reserved-word list for the Rust parser.
The current parser recognizes contextual English phrases rather than imposing
these tables as a global ban on variable names. See
`crates/devlish_core/src/lib.rs` (`parse_flat_statement`, `parse_expression`,
`parse_manifest_permission`, and `find_reserved_word_variable`) for enforcement.

Current syntax also includes `Use`, exact numbers, pattern helpers,
`Send prompt to the model`, `Run catalog tool`, scoped tool permissions, and rule metadata.
See `LANGUAGE_REFERENCE.md` and `STANDARD_LIBRARY_CURRENT.md` for the current
inventory. The parser recognizes complete phrases in context. `Allow the request`, `Deny the request` and `Defer to the operator's default decision` require a reason. They return `allow`, `deny` and `abstain` respectively. See [procedure grammar](LANGUAGE_GRAMMAR.ebnf) for the list, arithmetic, matching and skill forms. Prompt/file/server modes are CLI settings.

`Add` calculates a numeric sum and requires `and save as`. `Append` places a value at the end of a list or a file. File output requires `to file`. Only list operations accept `only if it is absent`.

## Historical vocabulary

These tables describe `Devlish::Parser::ReservedWords.all_terms` and
`EnglishParser#reserved_keyword?` in the Ruby implementation only.

## Semantic Reserved Vocabulary

### Time Units

| Term | Meaning |
| --- | --- |
| `second` | Time unit for seconds. |
| `minute` | Time unit for minutes. |
| `hour` | Time unit for hours. |
| `day` | Time unit for days. |
| `week` | Time unit for weeks. |
| `month` | Time unit for months. |
| `year` | Time unit for years. |
| `business_day` | Normalized internal token for "business day". |

### Money and Currency Terms

| Term | Meaning |
| --- | --- |
| `dollar` | Currency term for US dollars. |
| `euro` | Currency term for euros. |
| `pound` | Currency term for pounds sterling. |
| `yen` | Currency term for yen. |
| `usd` | Currency term for values explicitly labeled USD. |
| `amount` | Generic currency-like amount term. |
| `price` | Generic price or monetary value term. |
| `cost` | Generic cost term. |
| `fee` | Generic fee term. |
| `payment` | Generic payment amount term. |
| `value` | Generic monetary or numeric value term. |

### Percentage Terms

| Term | Meaning |
| --- | --- |
| `percent` | Percentage term. |
| `percentage` | Percentage term. |
| `rate` | Generic rate term, inferred as percentage-like. |

### Numeric Terms

| Term | Meaning |
| --- | --- |
| `number` | Generic integer-like number term. |
| `count` | Counting quantity term. |
| `quantity` | Quantity term. |
| `total` | Aggregate numeric total. |
| `sum` | Aggregate numeric sum. |

### Date and Time Pattern Terms

| Term | Meaning |
| --- | --- |
| `date` | Date-like value term. |
| `datetime` | Date-and-time value term. |
| `timestamp` | Timestamp-like value term. |

### Action Verbs

| Term | Meaning |
| --- | --- |
| `check` | Check or verification action. |
| `require` | Requirement action. |
| `must` | Required-modality marker. |
| `may` | Optional-modality marker. |
| `find` | Extraction or lookup action. |
| `extract` | Extraction action. |
| `parse` | Parsing or interpretation action. |
| `save` | Store or retain action. |
| `set` | Assignment or establishment action. |
| `compare` | Comparison action. |
| `validate` | Validation action. |
| `calculate` | Calculation action. |
| `if` | Conditional marker. |
| `unless` | Negative conditional marker. |
| `when` | Conditional or event marker. |

### Comparison Terms

| Term | Meaning |
| --- | --- |
| `greater than` | Greater-than comparison. |
| `more than` | Greater-than comparison. |
| `above` | Greater-than comparison. |
| `over` | Greater-than comparison. |
| `exceeds` | Greater-than comparison. |
| `less than` | Less-than comparison. |
| `fewer than` | Less-than comparison. |
| `below` | Less-than comparison. |
| `under` | Less-than comparison. |
| `at least` | Greater-than-or-equal comparison. |
| `minimum` | Minimum-threshold comparison. |
| `no less than` | Greater-than-or-equal comparison. |
| `at most` | Less-than-or-equal comparison. |
| `maximum` | Maximum-threshold comparison. |
| `no more than` | Less-than-or-equal comparison. |
| `equals` | Equality comparison. |
| `is` | Equality comparison in semantic vocabulary. |
| `matches` | Equality or matching comparison. |
| `between` | Range comparison. |

### Logical Connectors

| Term | Meaning |
| --- | --- |
| `and` | Logical conjunction. |
| `or` | Logical disjunction. |
| `not` | Logical negation. |
| `but` | Contrastive connector. |
| `except` | Exclusion connector. |

### Quantifiers and Articles

| Term | Meaning |
| --- | --- |
| `all` | Universal quantifier. |
| `every` | Universal quantifier. |
| `each` | Universal quantifier. |
| `any` | Existential or permissive quantifier. |
| `some` | Existential quantifier. |
| `a` | Indefinite article used as an introducing quantifier. |
| `an` | Indefinite article used as an introducing quantifier. |
| `the` | Definite article used as a referencing marker. |
| `no` | Empty-set or none quantifier. |
| `none` | Empty-set or none quantifier. |

### Severity Levels

| Term | Meaning |
| --- | --- |
| `critical` | Highest severity label. |
| `high` | High severity label. |
| `medium` | Medium severity label. |
| `low` | Low severity label. |
| `info` | Informational severity label. |

### Status Words

| Term | Meaning |
| --- | --- |
| `valid` | Valid-state marker. |
| `invalid` | Invalid-state marker. |
| `present` | Present or exists-state marker. |
| `absent` | Absent-state marker. |
| `missing` | Missing-state marker. |
| `empty` | Empty-text marker: missing, or text of length 0. |
| `blank` | Blank-text marker: missing, or text that is empty or only whitespace. |
| `required` | Mandatory-state marker. |
| `optional` | Optional-state marker. |
| `forbidden` | Prohibited-state marker. |

## Parser Keyword-Ignore Vocabulary

These are the tokens the English parser treats as reserved when deciding
whether a capitalized word or phrase should be reported as an undefined term.

### Surface Grammar and Control-Flow Words

| Term | Meaning |
| --- | --- |
| `Every` | Trigger keyword. |
| `When` | Trigger or condition keyword. |
| `If` | Conditional keyword. |
| `Then` | Flow-control keyword. |
| `Else` | Alternative-branch keyword. |
| `And` | Logical connector keyword. |
| `Or` | Logical connector keyword. |
| `Not` | Negation keyword. |
| `Otherwise` | Else-branch keyword in English mode. |
| `For` | Loop-introducer keyword. |
| `Each` | Loop quantifier keyword. |

### Command and Action Words

| Term | Meaning |
| --- | --- |
| `Load` | Load statement keyword. |
| `Find` | Extraction statement keyword. |
| `Extract` | Extraction statement keyword. |
| `Save` | Storage keyword. |
| `Check` | Requirement or validation keyword. |
| `Validate` | Validation keyword. |
| `Search` | Service-search keyword. |
| `Create` | Service-entry creation keyword. |
| `Route` | Routing keyword. |
| `Copy` | Filesystem copy keyword. |
| `Move` | Filesystem move keyword. |
| `Delete` | Filesystem delete keyword or HTTP verb keyword. |
| `List` | Filesystem list keyword. |
| `Get` | HTTP verb keyword or filesystem stat keyword. |
| `Post` | HTTP verb keyword. |
| `Put` | HTTP verb keyword. |
| `Download` | HTTP download keyword. |
| `Respond` | Structured output keyword. |
| `Permissions` | Program manifest section header. |
| `Boundaries` | Program manifest section header. |
| `Callers` | Program manifest section header. |
| `Alias` | Binding keyword for aliasing one name to another. |
| `Nickname` | Binding keyword for nickname bindings. |
| `Symbol` | Binding keyword for symbolic bindings. |
| `Handle` | Binding keyword for handle bindings. |

### Built-In Nouns and Common Domain Nouns

| Term | Meaning |
| --- | --- |
| `Document` | Built-in document noun. |
| `Email` | Email action noun or verb. |
| `Notification` | Notification noun. |
| `Message` | Message-action noun. |
| `Messaging` | Messaging-service adjective or noun. |
| `Agent` | Service or automation actor noun. |
| `Invoice` | Common business document noun. |
| `Order` | Common business transaction noun. |
| `User` | Common application domain noun. |
| `Customer` | Common customer-domain noun. |
| `Vendor` | Common supplier-domain noun. |
| `Payment` | Common payment-domain noun. |
| `Record` | Generic record noun. |
| `File` | Generic file noun. |
| `Report` | Generic report noun. |
| `Data` | Generic data noun. |
| `Item` | Generic item noun. |
| `Line` | Generic line-item noun. |

### Requirement and Preposition Terms

| Term | Meaning |
| --- | --- |
| `Must` | Required-modality keyword. |
| `Should` | Advisory-modality keyword. |
| `Have` | Requirement verb. |
| `Has` | Requirement verb. |
| `Contains` | Requirement verb. |
| `Include` | Requirement verb. |
| `From` | Source preposition keyword. |
| `To` | Destination preposition keyword. |
| `As` | Alias or interpretation preposition keyword. |
| `With` | Attachment or argument preposition keyword. |
| `Using` | Parameter or argument-list keyword. |
| `Via` | Service channel keyword. |
| `Template` | Template argument keyword. |
| `Entry` | Service-entry noun used in create-entry grammar. |

### Articles, Quantifiers, and Time Words

| Term | Meaning |
| --- | --- |
| `All` | Universal quantifier keyword. |
| `The` | Definite article keyword. |
| `A` | Indefinite article keyword. |
| `An` | Indefinite article keyword. |
| `Day` | Time unit keyword. |
| `Week` | Time unit keyword. |
| `Month` | Time unit keyword. |
| `Year` | Time unit keyword. |
| `Hour` | Time unit keyword. |
| `Minute` | Time unit keyword. |
| `Monday` | Weekly trigger day name. |
| `Tuesday` | Weekly trigger day name. |
| `Wednesday` | Weekly trigger day name. |
| `Thursday` | Weekly trigger day name. |
| `Friday` | Weekly trigger day name. |
| `Saturday` | Weekly trigger day name. |
| `Sunday` | Weekly trigger day name. |

### HTTP Verbs

| Term | Meaning |
| --- | --- |
| `HTTP GET` | HTTP GET request keyword. |
| `Post to` | HTTP POST request keyword. |
| `Put to` | HTTP PUT request keyword. |
| `Delete the url at` | HTTP DELETE request keyword. |

### Structured Output

| Term | Meaning |
| --- | --- |
| `Respond with` | Return structured JSON data and exit successfully. |

### Communication and Service Words

| Term | Meaning |
| --- | --- |
| `Send` | Generic send-action keyword. |
| `Notify` | Notification-action keyword. |
| `Send Email` | Phrase-level reserved keyword for email actions. |

### Generic Guardrail Words Ignored During Term Validation

| Term | Meaning |
| --- | --- |
| `New` | Common state adjective. |
| `Old` | Common state adjective. |
| `Any` | Common quantifier also ignored by term validation. |
| `Requirements` | Generic requirement noun. |
| `Fails` | Generic failure verb or state word. |
| `Passes` | Generic success verb or state word. |

## Important Distinctions

- `ReservedWords.all_terms` is the historical Ruby semantic vocabulary.
- `EnglishParser#reserved_keyword?` is a practical parser guardrail list.
- Synonyms listed in `reserved_words.rb` are not automatically primary reserved
  terms unless they also appear in `all_terms` or the parser keyword list.

Examples:
- `verify` is a documented synonym for `check`, but `verify` is not itself in
  `ReservedWords.all_terms`.
- `search` is a documented synonym for `find`, but `search` is not itself in
  `ReservedWords.all_terms`, even though `Search` is in the parser keyword list.
- `business day` is the human phrase, but the semantic reserved token is
  `business_day`.

## Related Documents

- `docs/STANDARD_LIBRARY_CURRENT.md` - current language-layer and standard-library split
- `docs/LANGUAGE_REFERENCE.md` - current authoring guide
- `docs/LANGUAGE_GRAMMAR.ebnf` - statement grammar outline
- `docs/RESERVED_WORDS.md` - current pointer document
- `docs/RESERVED_WORDS.old.md` - archived old reserved-words document

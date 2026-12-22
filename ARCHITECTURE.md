# Chisel Architecture Spec

- [Project Identity](#project-identity)
- [Design Principles](#design-principles)
- [Core Vocabulary](#core-vocabulary)
- [Architectural Model](#architectural-model)
- [Registry Model](#registry-model)
- [Rule Resolution Model](#rule-resolution-model)
    - [Resolution Policies](#resolution-policies)
    - [Evaluation and Resolution](#evaluation-and-resolution)
    - [Example](#example)
- [Division of Responsibilities](#division-of-responsibilities)
- [MVP Scope](#mvp-scope)
- [Open Design Decisions](#open-design-decisions)

## Project Identity

Chisel is intended to be an independent, game system-agnostic tool for validating structured data and evaluating expressions against contextual data. It exposes its functionalities through a CLI, and is intended to be consumable by external applications.

Chisel is built with the VTT [Azurite](https://github.com/Godzilla1005/azurite-vtt) in mind.

## Design Principles

1. **Game system-agnosticism**: Chisel must not require intrinsic knowledge
   of any particular game system.
2. **Declarative configuration**: Game-system definitions, schemas,
   expressions, and rules are represented in human- and machine-readable JSON.
3. **Extensibility**: Users can define additional Rulesets, namespaces, Facets,
   schemas, and rules without modifying Chisel's source code.
4. **Non-destructive operation**: Chisel's initial responsibilities do not
   include modifying persistent user data.
5. **Interoperability**: Chisel produces machine-readable results and
   diagnostics suitable for consumption by other applications.
6. **Independence**: Though intentionally built for Azurite, Chisel must remain
   useful without Azurite/for general use.

## Core Vocabulary

| Term           | Definition                                                                                        |
| -------------- | ------------------------------------------------------------------------------------------------- |
| Facet          | A structured definition belonging to, or establishing, a registry.                                |
| Root Facet     | A Facet that establishes a registry and defines its configuration. Also referred to as a Ruleset. |
| Member Facet   | A Facet belonging to a registry.                                                                  |
| Registry       | The runtime collection of indexed Member Facets associated with a Root Facet.                     |
| Namespace      | A user-defined classification of Member Facets within a registry, associated with a schema.       |
| Schema         | A definition of the expected structure and constraints of data.                                   |
| Reference      | An identifier used to locate an entry within a registry.                                          |
| Context        | Data supplied to Chisel for evaluation.                                                           |
| Expression     | An evaluable description of a computation, condition, or value.                                   |
| Rule           | A named definition describing how a particular result is determined.                              |
| Contribution\* | An expression supplied towards the resolution of a rule.                                          |
| Group          | A named collection of contributions within a rule.                                                |
| Policy         | The operation governing how contributions within a group are resolved.                            |

\*Contributions aren't inherently or necessarily numerical; they may provide
booleans, strings, collections, dice expressions, etc.

## Architectural Model

```
                 ┌───────────────────────┐
                 │ External Applications │
                 └────── ▴ ─────┬────────┘
                         │      │
┌────────────────────────┴───── ▾ ──────────────────────────┐
│                         Chisel                            │
│                                                           │
│ ┌────────────────────────┐ ┌────────────────────────────┐ │
│ │       Validator        │ │         Evaluator          │ │
│ │                        │ │                            │ │
│ │ Structural correctness │ │ Expression/rule resolution │ │
│ └────────────────────────┘ └────────────────────────────┘ │
│                                                           │
│            Registry + Reference resolution                │
│                                                           │
└─────────────────── ▴ ─────────────┬───────────────────────┘
                     │              │
                     │              │
                     │              │
                     │              │
         ┌───────────┴───────────── ▾ ─────────┐
         │ ┌─────────────────────────────────┐ │
         │ │      Root & Member Facets       │ │
         │ │                                 │ │
         │ │  Namespaces, rules, data, etc.  │ │
         │ └─────────────────────────────────┘ │
         │ ┌─────────────────────────────────┐ │
         │ │          JSON Schemas           │ │
         │ │                                 │ │
         │ │ Structural req's for Facet data │ │
         │ └─────────────────────────────────┘ │
         └─────────────────────────────────────┘
```

## Registry Model

The following principles are established:

- A Ruleset is a Root Facet.
- Every Member Facet belongs to a registry.
- Namespaces are declared by Root Facets, not hardcoded into Chisel.
- Each namespace is associated with a schema.
- Member Facets identify their registry through a game-system identifier.
- Facet identifiers must be unique within their registry.
- Reference resolution is native to Chisel.
- Chisel ships with a minimal native schema for validating Root Facets.

For illustration, multiple registries might coexist as follows:

| `ruleset:dnd/5_5e` | `ruleset:dnd/5e`   |
| ------------------ | ------------------ |
| `class:fighter`    | `class:fighter`    |
| `class:wizard`     | `class:wizard`     |
| `ability:strength` | `ability:strength` |
| `spell:wish`       | `spell:wish`       |

## Rule Resolution Model

A Rule defines a collection of named Groups. Each Group is associated with a
Policy. Applicable Facets supply Contributions to those Groups, and the Rule's
formula may combine the resolved results of its Groups to produce a final
result.

Both Root and Member Facets may supply Contributions. Membership in a registry
does not by itself make a Contribution applicable; the Context must establish
which Facets are relevant, and any additional requirements associated with
their Contributions must be satisfied.

```
         ┌───────────────┐         ┌───────────────┐
         │  Root Facets  │         │ Member Facets │
         └───────┬───────┘         └───────┬───────┘
                 │                         │
                 └────────────┬────────────┘
                              ▾
                 ┌─────────────────────────┐
                 │      Contributions      │
                 │   Filtered by Context   │
                 └────────────┬────────────┘
                              │
          ┌───────────────────┼───────────────────┐
          ▾                   ▾                   ▾
  ┌───────────────┐   ┌───────────────┐   ┌───────────────┐
  │    Group A    │   │    Group B    │   │    Group C    │
  │     select    │   │      sum      │   │    product    │
  └───────┬───────┘   └───────┬───────┘   └───────┬───────┘
          │                   │                   │
          └───────────────────┼───────────────────┘
                              ▾
                 ┌────────────┬────────────┐
                 │     Rule Expression     │
                 └────────────┬────────────┘
                              │
                              ▾
                 ┌────────────┬────────────┐
                 │     Resolved Result     │
                 └─────────────────────────┘
```

### Resolution Policies

Chisel defines the operations available for resolving Groups; Rulesets
determine which Policy is associated with each Group. Group names and their
meaning are supplied by the Ruleset and are not intrinsic to Chisel. Multiple
Groups may use the same Policy.

The following Policies are preliminary candidates for Chisel:

| Policy    | Behaviour                                    | Example input   | Example result   |
| --------- | -------------------------------------------- | --------------- | ---------------- |
| `select`  | Select an applicable Contribution.           | `[2, 4, 6]`     | A selected value |
| `sum`     | Add applicable values.                       | `[2, 4, 6]`     | `12`             |
| `product` | Multiply applicable values.                  | `[2, 4, 6]`     | `48`             |
| `min`     | Resolve to the minimum applicable value.     | `[2, 4, 6]`     | `2`              |
| `max`     | Resolve to the maximum applicable value.     | `[2, 4, 6]`     | `6`              |
| `collect` | Preserve applicable values as a collection.  | `[2, 4, 6]`     | `[2, 4, 6]`      |
| `any`     | Determine if any applicable value is true.   | `[true, false]` | `true`           |
| `all`     | Determine if all applicable values are true. | `[true, false]` | `false`          |

A Policy need not be purely computational; `select`, for example, may require
a decision by the user. If no selection has been provided and one is required,
Chisel should return the available alternatives and indicate that a selection
is required. The invoking application can then obtain the selection and
supply it as part of the Context in a subsequent invocation.

### Evaluation and Resolution

Expression evaluation and Rule resolution are distinct operations of the
Evaluator. The former evaluates an individual Expression against Context,
whereas the latter coordinates the evaluation of multiple Expressions and the
resolution of their Groups.

Rule resolution can be conceptualised as follows:

1. Identify the Rule and its Groups.
2. Collect the Contributions associated with the Rule from the Root Facet and
   relevant Member Facets.
3. Determine which Contributions are applicable to the current Context.
4. Evaluate the applicable Contributions.
5. Resolve each Group in accordance with its Policy.
6. Evaluate the Rule's Expression using the resolved values of its Groups.
7. Return the result, retaining the provenance of its Contributions and any
   relevant diagnostics.

A required but unresolved selection, an invalid Expression, and the absence of
applicable Contributions are distinct outcomes. Chisel must not silently
substitute one for another. The precise handling of empty Groups, defaults, and
errors remains to be defined.

### Example

Armor Class in D&D can be modelled as a Rule with two Groups: `base`,
containing alternative calculations (players are provided one or more ways to
calculate their Armor Class, in which only one may be chosen), and `bonus`,
containing additive modifiers that are not mutually exclusive. The value of the
Rule is the sum of the resolved values of these Groups.

The following JSON is illustrative of the model; it is not a finalised schema
or a commitment to the syntax of the expression language.

```json
{
    "id": "rule:armor_class",
    "groups": {
        "base": {
            "policy": "select"
        },
        "bonus": {
            "policy": "sum",
            "default": 0
        }
    },
    "formula": "@base + @bonus"
}
```

The Root Facet may supply the default Armor Class calculation:

```json
{
    "rule": "rule:armor_class",
    "group": "base",
    "formula": "10 + @character.ability:dexterity.modifier"
}
```

Member Facets may supply alternative calculations to the same Group. A
Barbarian's Unarmored Defense, for instance, may supply a Contribution
resembling the following:

```json
{
    "rule": "rule:armor_class",
    "group": "base",
    "formula": "10 + @character.ability:dexterity.modifier + @character.ability:constitution.modifier",
    "when": "!@character.armored"
}
```

An item may instead supply a Contribution to a different Group:

```json
{
    "rule": "rule:armor_class",
    "group": "bonus",
    "formula": "1"
}
```

Assuming eligibility for all the applicable alternatives has been established,
the resolution of the Rule may resemble the following:

| Group   | Source                        | Value | Resolution |
| ------- | ----------------------------- | ----- | ---------- |
| `base`  | Default Armor Class           | 13    |            |
| `base`  | Monk's Unarmored Defense      | 15    | Selected   |
| `base`  | Barbarian's Unarmored Defense | 17    |            |
| `bonus` | Ring of Protection            | +1    | Summed     |
| `bonus` | Haste                         | +2    | Summed     |

The selected base value is `15`, and the summed bonus value is `3`; the Rule's
final result is consequently `18`.

This example demonstrates the mechanism, not the complete eligibility,
equipment, or multiclassing rules of D&D.

Chisel must not know what Armor Class, a Monk, or a Barbarian is. The Ruleset
supplies the mechanical relationship between the Groups, while the applicable
Facets supply the Contributions.

## Division of Responsibilities

Chisel is responsible for understanding and evaluating game-system data, not
for applying that data within a tabletop session.

| Responsibility                            | Software |
| ----------------------------------------- | -------- |
| Dice evaluation                           | Chisel   |
| Expression evaluation                     | Chisel   |
| JSON Schema validation                    | Chisel   |
| Managing multiplayer permissions          | Azurite  |
| Obtaining player decisions                | Azurite  |
| Persisting game state                     | Azurite  |
| Presenting game data and character sheets | Azurite  |
| Registry and Reference resolution         | Chisel   |
| Rule and Contribution resolution          | Chisel   |
| Updating game state                       | Azurite  |

Azurite may supply existing game state to Chisel as Context and consume its
results without delegating ownership of that state to Chisel. Chisel's initial
implementation is non-destructive; it calculates or validates data rather than
applying persistent changes to it.

## MVP Scope

The following are proposed development milestones; their order is preliminary.

1. **Structural validation**: Load JSON data and schemas, resolve schema
   references, validate the data against its schema, and return useful machine-
   readable diagnostics.
2. **Core Expression evaluation**: Evaluate literals, arithmetic, comparisons,
   logical operators, and supported functions.
3. **Contextual evaluation**: Access and traverse contextual JSON values,
   including objects and collections.
4. **Registry management**: Load Root and Member Facets, register namespaces,
   index Member Facets, and resolve References.
5. **Dice Expressions**: Parse and manipulate dice notation, calculate
   deterministic properties such as averages, and produce roll results.
6. **Rule resolution**: Determine applicable Contributions, resolve Groups
   according to their Policies, and evaluate the resulting Rule Expression.

Chisel's initial scope does not include the following:

- Persistent user data manipulation.
- Multiplayer communication or synchronisation.
- Graphical user interfaces.
- Package distribution and dependency management.
- Ruleset inheritance and campaign-specific overrides.
- Automated schema migration.
- Execution of arbitrary user-supplied code.

## Open Design Decisions

The conceptual architecture is established, but the following details
remain undecided:

- [x] The choice of programming language and libraries.
- [ ] The precise schemas for Root Facets, namespace registrations, and other
  Chisel-specific metadata, including how schema versions are represented.
- [ ] The grammar, syntax, and supported value types of the Expression language.
- [ ] How relevant Member Facets are identified and supplied as Context.
- [ ] Whether References are resolved explicitly, implicitly, or through a
  combination of both mechanisms.
- [ ] The precise set of native Policies, their input and output types, treatment
  of empty Groups, defaults, and error semantics.
- [ ] How selections are represented, how individual Contributions are identified,
  and what diagnostics and provenance are returned.
- [ ] Handling of cyclic References and cyclic Rule dependencies.
- [ ] The CLI interface, structured output format, and integration mechanism
  between Chisel and Azurite.

These details may be decided independently as the corresponding milestones
are developed.

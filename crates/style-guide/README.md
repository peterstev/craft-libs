# Craft Style Guide

A guide gives document and presentation editors a shared set of named styles. A guide can store
its theme inline in a single JSON file or refer to a sibling `.thmx` theme package. Load it
offline to get font references, point sizes, and colors that retain their theme links.

## Run the example

```sh
cargo run --locked -p craft-style-guide --example load_guide
```

The example writes the original Orchard Studio sample into a temporary folder and reads both
files through that folder. Pass a guide file or an existing guide folder after `--`.

## Version 1

Use `schemaVersion: 1`, a display `name`, a `theme`, and a `styles` object. The
[single-file example](fixtures/Orchard-Studio.json) shows an inline theme with `fonts.major`,
`fonts.minor`, and all twelve palette slots in `colors`. Use six hexadecimal RGB digits per
slot, with an optional leading `#`. The [companion example](fixtures/style-guide.json) shows
how to name a sibling `.thmx` as the theme. Conventionally named roles
include `title`, `subtitle`, `heading1` through `heading3`, `body`, `caption` and `quote`. You can
also define custom roles. Applications decide how to map those roles to elements in a document.

- Each style role must be unique. Page and slide sizes are independent, positive point
  values that must remain finite and positive at single precision.
- A font role is `major` or `minor`. The default weight is 400. For page styles, weights other
  than 400 and 700 require an exact `faceName`. Optional `fontSources` entries for `major` and
  `minor` carry `publisherUrl`, `installNotes`, and `fallback` as informational strings.
- Colors name one of the twelve physical theme slots. Optional `lumMod` and `lumOff` values
  are integers from 0 through 100000, applied in that order.
- Readers ignore optional fields they do not recognize. A new incompatible format needs a new
  schema version. An unknown schema version fails before any companion file is opened.

### Optional paragraph settings in the local draft

A role may specify `paragraph` without a page size. For example,
`"bodyText": {"paragraph": {"lineSpacing": {"rule": "multiple", "value": 1.15}, "spaceAfterPt": 6.8}}`
requests 115% line spacing and 6.8 points after a paragraph. The other properties stay unspecified.
For `exactly` and `atLeast` the line height is in points.

The remaining optional keys are `alignment` (left, center, right, justify or distribute),
`spaceBeforePt`, `leftIndentPt`, `rightIndentPt`, `firstLineIndentPt` and `hangingIndentPt`.
Use at most one special indent. A zero clears that indent. Only left and right indents may be
negative. Unknown fields, nulls and empty paragraph objects are rejected. Consumers check that
the target accepts paragraph properties and report any unsupported conversions.

The library accepts the manifest as a stream and calls the file opener for a companion theme.
Use a directory capability or the caller's equivalent authorization when opening that sibling.
The library bounds both streams and uses the existing OPC reader and DrawingML theme parser.
It returns the theme's color and font schemes. Applying the guide to a document or presentation
is the consuming application's responsibility.

The Orchard Studio name, manifest, and theme palette are original fixtures created for
[craft-libs #8211](https://github.com/storytold/craft-libs/issues/8211). The theme names fonts as
metadata and contains no fonts or external assets. The theme part and color references follow
ECMA-376 Part 1, chapter 20, and the package follows Part 2.

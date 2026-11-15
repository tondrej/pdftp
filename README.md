# pdftp

PDF template processor inspired by [pdfium][1]'s [fixup_pdf_template][2]

Expands a hand-written PDF testcase (template) into a valid PDF file.

There are several places in a PDF file where byte-offsets are required. This
tool replaces `{{name}}`-style tags in the input with calculated results.

| tag                                          | description                                                                                                                         |
|----------------------------------------------|-------------------------------------------------------------------------------------------------------------------------------------|
| `{{def name [value]}}`                       | defines a named variable with an optional value.                                                                                    |
| `{{endstream}}`                              | expands to `endstream`, ending the stream data. The line break right before it is not part of the data.                             |
| `{{freeobject alias}}`                       | marks the object with the given alias free in the current xref section; expands to nothing.                                         |
| `{{freeobject x y}}`                         | marks object `x y` free in the current xref section; expands to nothing.                                                            |
| `{{header [version]}}`                       | expands to the header comment required for PDF files. Optional `version` is expected in the format `major`.`minor`. Default is 1.7. |
| `{{if name [value]}}`/`{{else}}`/`{{endif}}` | conditional processing depending on existence or value of the named variable.                                                       |
| `{{include path/to/file}}`                   | inserts and processes another template file.                                                                                        |
| `{{includeraw path/to/file}}`                | inserts file's contents into output as raw data (without processing it).                                                            |
| `{{object alias}}`                           | expands to `x y obj` declaration of the object, associating it with the given alias.                                                |
| `{{object x y}}`                             | expands to `x y obj` declaration, noting the offset.                                                                                |
| `{{prevxref}}`                               | expands to the offset of the previous xref table, for `/Prev` in non-standard trailers.                                             |
| `{{ref alias}}`                              | expands to `x y R` reference to the object with the given alias.                                                                    |
| `{{ref x y}}`                                | expands to `x y R` reference.                                                                                                       |
| `{{startxref}}`                              | expands to a startxref directive followed by a correct offset.                                                                      |
| `{{startxrefobj alias}}`                     | expands to a `startxref` directive followed by correct offset pointing to the start of the object with the given alias.             |
| `{{startxrefobj x y}}`                       | expands to a `startxref` directive followed by correct offset pointing to the start of `x y obj`.                                   |
| `{{stream}}`                                 | expands to `stream`, starting the stream data of the current object (after the line break that follows).                            |
| `{{streamlen}}`                              | expands to the length of the enclosing `stream`.                                                                                    |
| `{{trailer}}`                                | expands to a standard trailer with `catalog` as the `/Root` and, from the second `{{xref}}` on, `/Prev`.                            |
| `{{trailersize}}`                            | expands to the size of the trailer, to be used in non-standard trailers.                                                            |
| `{{undef name}}`                             | undefines (removes) a named variable.                                                                                               |
| `{{var name}}`                               | expands to value of the named variable.                                                                                             |
| `{{xref}}`                                   | expands to an xref table of the objects declared or first referenced since the previous `{{xref}}`, noting the offset.              |

## Tag arguments

Text outside tags is copied byte for byte, so a template may contain any bytes, e.g. binary data or Latin-1 strings.
A tag itself must be valid UTF-8.

Words in a tag are separated by any whitespace (spaces or tabs). To use a value or path containing whitespace, put it
in double quotes, e.g. `{{if title "Hello World"}}` or `{{include "my part.in"}}`. Inside quotes, `\x` stands for `x`,
so `\"` is a quote and `\\` is a backslash. A tag can't span lines or contain `}}`, even in quotes.

## Escaping

A backslash `\` escapes the character following it:

- `\` followed by a line break (LF, CRLF or CR) continues the line: the line break and the leading spaces and tabs of
  the next line are not written.
- `\x` for any other character `x` writes just `x`, e.g. `\\` writes `\` and `\{{` writes `{{` instead of starting a
  tag.
- `\` at the end of the file is an error.

To write a backslash into the output, e.g. for escapes in PDF literal strings, double it: `(a \\(b\\) c)` writes
`(a \(b\) c)`.

## Tag order

Offsets are only known for parts of the output that precede the tag using them, so the tags must appear in this
order:

1. `{{object ...}}` of every object listed in an xref table, before that `{{xref}}`.
2. `{{xref}}`, before the `{{startxref}}` pointing to it.
3. `{{startxref}}`.

An object declared after an `{{xref}}` is listed in the next one. `{{startxref}}` points to the most recent `{{xref}}`
before it. It fails with an "Invalid directive" error when there is no `{{xref}}` before it, or when objects have been
declared or first referenced since that `{{xref}}`, i.e. when it comes before the `{{xref}}` of its own section. To
write a deliberately wrong `startxref` offset, write it by hand instead of using the tag.

`{{startxrefobj ...}}` must come after the `{{object ...}}` it points to; otherwise processing fails with an "Object
not found" or "Alias not found" error.

## Object numbers

Object numbers start at 1 (object 0 is reserved) and generation numbers range from 0 to 65535; other numbers fail
with an "Invalid directive" error.

An alias starts with an ASCII letter, followed by ASCII letters, digits, `_` or `-`, e.g. `page1_contents`. Anything
else fails with an "Invalid directive" error, so `{{ref 5}}` is not allowed: write `{{ref 5 0}}` to refer to object 5.

An alias gets its object number when it is first used (by `{{object alias}}`, `{{ref alias}}` or
`{{startxrefobj alias}}`): one more than the highest object number used so far, with generation 0.

An object may be declared once in each xref section, so it can be declared again in a later section, e.g. for an
incremental update. Declaring it twice in the same section fails with an "Invalid directive" error. It must always be
declared the same way: either by its alias or by its number. Declaring an aliased object by its number with
`{{object x y}}` fails with an "Invalid directive" error. Referencing it by its number with `{{ref x y}}` is allowed.

One xref section can't list two generations of the same object number, e.g. `{{object 1 0}}` and `{{object 1 1}}`, or
`{{object 1 0}}` and `{{ref 1 1}}`; `{{xref}}` then fails with an error naming both generations. A new generation
belongs in a later section.

An object that is only referenced, never declared, gets a free entry in the xref. If another generation of the same
object number was declared before, that free entry would delete it, so `{{xref}}` fails with an error instead.

## Freeing objects

`{{freeobject ...}}` deletes an object declared in an earlier xref section: the next `{{xref}}` lists it as free, with
the generation number increased by one, e.g. `0000000000 00001 f` for object `1 0`. It expands to nothing.

The free entries form one list across all xref tables, with object 0 as its head: each free entry holds the number of
the next free object, the last one 0. A table puts its own free entries first, by object number, followed by the
previous list. A table that declares a free object again keeps only the part of the previous list after it, because
the entry before it can't be changed any more. Object 0 is listed in the first table and in every later one that
changes the list.

The object must have been declared before; otherwise it fails with an "Object not found" or "Alias not found" error.
Freeing it in the section that declares it, freeing it again before declaring it again, or declaring it again in the
section that frees it fails with an "Invalid directive" error. It can be declared again in a later section. References
to it are still written as they are.

## Incremental updates

A template can contain several xref sections, e.g. for incremental updates. Each `{{xref}}` lists only the objects
declared, freed or first referenced since the previous `{{xref}}`, and object 0 when it is the first one or when the
free list changes (see [Freeing objects](#freeing-objects)). `{{trailersize}}` and the `/Size` of `{{trailer}}` count
all objects so far.

Every trailer after the first must point to the previous xref table with `/Prev`. `{{trailer}}` adds it; a
hand-written trailer can use `/Prev {{prevxref}}`. Using `{{prevxref}}` before the second `{{xref}}` fails with an
"Invalid directive" error.

See examples in the [data][3] directory.

[1]: https://pdfium.googlesource.com
[2]: https://pdfium.googlesource.com/pdfium/+/refs/heads/main/testing/tools/fixup_pdf_template.py
[3]: data/
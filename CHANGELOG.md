# Changelog

## 1.6.0
- Added imports for other `.bs` source files, including relative paths, nested imports and duplicate-import protection.
- Kept native shared-library imports working alongside source modules.
- Removed the hard-coded one-million-iteration loop ceiling.
- Added optional loop limits through `--max-iterations` and `BS_MAX_ITERATIONS`; unlimited by default.
- Added the `not` logical-negation keyword; `!` remains supported.
- Replaced the old C-library example README with a project overview and usage guide.

## 1.5.0
- Native ABI v2: lists and dictionaries can be passed to and returned from libraries.
- Libraries export `bs_module_abi_version` (done by `BS_INIT`); v1 libraries keep working.
- `jsonlib`: added `json_parse` and `json_stringify`; `json_set` accepts lists and dictionaries.
- `basic_libs.h`: `extern "C"` support for C++ and clearer lifetime rules.

## 1.4.0
- Added `bs bundle <arquivo.bs> [diretório-de-saída]` to package the Basic Script runtime, source file, and imported native libraries.
- Bundled executables automatically run the adjacent same-name `.bs` file when launched without arguments.
- Documented platform-specific bundle behavior and its interpreted-runtime model.



## 1.3.0
- Added `include/basic_libs.h`, the first stable C extension header (ABI v1).
- Native modules export `bs_module_init` and register C callbacks with `BS_API`.
- Registered C functions can be called directly from Basic Script.
- Added scalar/string/error value conversion and a working `mathlib` C example.
- Arrays and dictionaries are intentionally not part of ABI v1 yet.

## 1.2.1

- Added `import module` syntax for loading native shared libraries from the directory containing the entry `.bs` file.
- Added platform-specific library extensions: `.dll`, `.so`, and `.dylib`.
- Added duplicate-import protection and diagnostics for missing or unloadable libraries.
- Added parser and library-path tests.
- Native C function registration and calls are now implemented in 1.3.0.


## 1.2.0
- Added array literals (`[]`), indexing and indexed assignment.
- Added dictionary literals (`{key: value}`), lookup and indexed assignment.
- Added collection functions: `push`, `pop`, `insert`, `remove`, `contains`, `join`, `split`, `keys`, `values`, `has_key` and `delete`.
- Extended `len`, `type`, `str` and truthiness to collections.

## Basic Script 1.1.1

- Fixed parsing of `else if` chains.
- A complete `if` / `else if` / `else` chain now requires exactly one closing `end`.
- `else if` works on the same line or on separate lines (`else` followed by `if`).
- Added parser regression tests for single-line, multiline, and multi-branch chains.

## Basic Script 1.1.0

- Initial 1.1 release with 13 native standard-library functions.

# Changelog

## [Unreleased]

### Added

- `execute_structural_edits` deletes keyed `.gitignore` rules in one verified batch. It preserves comments, blank lines, and bytes outside the selected lines. The operation requires a registered cached gitignore parser.

- **A three-way merge can settle its own conflicts.** `ThreeWayMergePolicy.conflict_resolution` is `conflict` (the default, and the behaviour so far) or `ours`: where both sides changed one place differently, ours stands and the merge is clean. What ours deleted stays deleted, and an item of a list one side removed does not contest the items beside it. With the template a file was last merged with as the base, a tool can apply a new template without undoing what the file's owner changed.

- `DirectionalMergePolicy.add_template_only_items: false` leaves the items of a list both sides hold as the current source has them, while the template's other nodes are still added.

### Fixed

- Gitignore parsing now accepts a final pattern or comment without a newline. Merge and CRISPR use the original source offsets and never expose the temporary parser terminator.

- Every family with lists (YAML, JSON, TOML, Ruby) adds the same items of a template's list in a two-way merge. A missing item is added, unless the destination has an item of its own in that spot: then the destination's stands, or the template's with `preference: template`. An item the destination has elsewhere in the list is not added again. YAML used to add a template's `MIT` beside a project's own `AGPL-3.0-only`; JSON, TOML and Ruby used to repeat an item the destination had moved. This holds for items with a name too, such as workflow steps and Dependabot entries, except that a preferred template never removes a named item of the destination's. When one side writes the list on one line and the other on several, the destination's layout stands; JSON, TOML and Ruby used to leave the template's items out.

- A YAML merge no longer adds a changed sequence item beside itself. An item that is a mapping is known by its `id`, `name`, `uses` without the version, or `package-ecosystem` with its directory, and its entries are merged, two-way and three-way. An item with none of these is matched by its place, and the destination's stands.

- A YAML step that runs the one action of its name on both sides is one step under any name: its entries are merged when it was renamed, or opens with another entry. A block sequence's items are no longer written into a flow sequence.

- YAML sequence items that say different things stay different items: Dependabot updates with different `directories`, steps with different `id`s that run one action, and a quoted `"true"`, `"1.0"` or `".inf"` beside the plain one. A directory may hold a comma or ` #`.

- Two sides that change one Java `static` or instance initializer differently conflict, as do a change and a removal. The merge used to keep both blocks or the changed one without a word.

- A Markdown section a template adds keeps its text when the destination already has every link definition in it. The whole section was dropped.

- A Rust template's grouped `use` is added without the names the destination already imports. It was dropped with all its other imports. Items under `#[cfg]` conditions that exclude each other, such as `unix` and `windows`, may declare one name, and are different items when they share one path.

- A two-way merge through `execute_operation` that falls back to a text merge reports a `merge2.merged_as_text` warning. It used to return a clean result without a word, even when template additions were missing.

- A Go template keeps its other declarations when the destination already holds everything in one of its `var`, `type` or `import` blocks. Such a merge fell back to text and dropped them.

- A Go import alias, a Rust `fn`, `const` or `static`, and a Rust unit or tuple struct's constructor each declare a name. A merge no longer adds a second declaration of one.

- A static class field in TypeScript and JavaScript is not the instance field of the same name.

- A file header keeps the blank line below it when a two-way merge adds a declaration above the destination's first one. The header used to become the added declaration's comment.

- A TypeScript getter, setter and static method are different members. A template's setter was dropped when the destination had only the getter.

- A three-way merge honors the caller's `conflict_marker_size` and labels in every family. Only the Git JSON profile did; the others refused the request.

- A Ruby method keeps its visibility in a block that declares methods (`included do`, `class_methods do`, `X.class_eval do`), and a bare `module_function` applies only to the methods it was written for. A template's `private` is no longer added when none of the methods below it are.
- `preference: template` applies to a method whose visibility differs between the sides: the template's method replaces the destination's instead of being dropped without a word.

- A Go declaration is one declaration, alone or in a parenthesised block. `import "os"` and `import ("os")`, and likewise `var`, `const` and `type`, no longer merge into a file that declares a name twice.

- A TOML path is defined once wherever it is written. `serde = { … }` in `[dependencies]`, `serde.version = …` and `[dependencies.serde]` all define one path, and the walk no longer combines them into a file TOML readers reject. A two-way merge keeps the destination's definition and still adds the other entries of the template's table. A three-way merge reports a conflict.

- The recursive walk keeps a trailing comment with the final member of an inline collection when that member gains a sibling.

- The TOML walk rejects a subtable declared before its parent array element. Later array elements can still define their own subtables.

- The TOML walk rejects an explicit top-level header that redefines a table created by a dotted key. A header can still add a separate subtable below that table.

- The TOML walk rejects dotted definitions that extend an assigned key, including a key assigned an inline table. Quoted dots remain part of a single key.

- A two-way TOML merge keeps the destination when a key, table, or array of tables declares the same name as a different kind in the template. Independent template additions still merge.

- The TOML walk rejects duplicate keys and conflicting table definitions within a scope, even when the grammar accepts them. Independent instances of an array of tables still merge.

- Go typed analysis recognizes multiline import blocks and attributes the opening keyword, individual import specs, closing parenthesis, and their comments to the correct source ranges.

- The Ruby walk recognizes inline method visibility declarations such as `private def foo`. A template no longer adds a second method of the same name beside one declared inline.

- In the Gemfile dialect, a gem declaration with a postfix `if` or `unless` is matched with the unguarded declaration of the same gem. The preferred side supplies the full statement.

- Tree-sitter Ruby heredoc bodies keep their opening statement’s identity in the walk, matching Prism when nearby statements are added or paired.

- The Ruby walk keeps additions above the `__END__` marker. The data section is merged as one final member and stays outside the statement walk.

- The Ruby walk descends into bracketed arrays in assignments, preserving member order and supplying a comma when combined additions need one. This works with Prism and tree-sitter.

- The RBS merge entry point descends into matching classes, modules, and interfaces. It adds missing members while keeping destination signatures and preserving public and private sections.

- The Ruby walk respects bare visibility switches in class and module bodies. Adding a private method no longer makes existing public methods private, and a method already declared in another visibility section is kept once.

- The Ruby walk can merge the first statements of empty class, module, singleton class, and block bodies with Prism or tree-sitter. A template can add the first gem to an empty Gemfile group.

- The walk can merge multiline collections structurally when a separator begins the next member's line. Appending a member to an array that uses leading commas preserves that style.

- The TOML walk matches bare, literal-quoted, and basic-quoted spellings of the same key. A dot inside a quoted key stays part of that key.

- An empty RBS class, module, or interface can receive its first members from both sides of a three-way merge. The walk aligns the declaration header and closing keyword around the added members.

- The Ruby walk matches calls whose first argument is the same plain Ruby string in single or double quotes. A Gemfile merge keeps one declaration when the two inputs quote the same gem name differently.

- Three-way TOML merges keep distinct pairs added to the same empty inline table, even when both sides add spaces inside the braces. The walk writes the comma between the pairs if no input has one to copy.

- A member a two-way merge adds from the template brings the blank line that followed it there, when the current member that now follows it has none above it. The template wrote that line to keep the addition apart from what follows, so it is the addition's. It was lost when the current file's first member had a comment above it (`gem "a"`, a blank line, `gem "b"` merged into `# mine` / `gem "b"` gave `gem "a"` directly above `# mine`), and when the member that follows is one only the current file has. A current member that has its own blank line keeps it, and none is added.

### Added

- C, C++, C#, Java and JavaScript merge by the recursive walk: `kernel.c.declarations.v1`, `kernel.cpp.declarations.v1`, `kernel.csharp.declarations.v1`, `kernel.java.declarations.v1` and `kernel.javascript.declarations.v1` for `merge2` and `merge3`, and the same languages in `ast-merge-git` and the `smorg` driver. A declaration is found inside an include guard, an `#ifdef` branch, a namespace, `extern "C"` or a class. C++ members stay in their access section.
- `kernel.yaml.document.v1` merges YAML over the tree-sitter tree, for hosts without Psych.
- `kernel.text.lines.v1` merges any text. TreeHaver parses the language `text` itself, without a grammar.
- `generic_merge::merge_generic_tslp` is the two-way merge of `merge_generic_tslp_three_way`.

- Ruby's typed walk accepts the `gemfile` dialect. It pairs unqualified, non-block `source` and `gemspec` declarations by name, while source blocks still pair by their arguments.

- Typed Ruby two-way merges accept `preference: "template"` to replace differing matched leaves. Set `add_template_only_nodes: false` to suppress template-only additions. The default retains every destination byte, and both modes verify the exact source of the output and reparse it. Template preference requires a structural merge result.

- Expose `register_prism_parser` so bindings can explicitly select the bundled Prism parser for Ruby operations. Registration is idempotent and rejects an occupied `prism` ID when it belongs to another provider.

- **A merge writes a separator where it has none to copy.** A member that gains a sibling gains the separator its group's profile declares (`,` in JSON objects and arrays, TOML arrays and inline tables), as a node added to a tree would. `{"x":{"add":2}}` merged into `{"x":{"keep":1}}` is now `{"x":{"add":2,"keep":1}}`, and both sides adding the first member of `{}` merge. A separator is still copied when the group, or the file, has one, so its spacing is the file's.
  - The evidence says so: such a piece is a `MergePiece` with `written`, and a source segment (`SourceByteSegment`, `DirectionalByteSegment`) with `written` holding the text, an empty `source_range` at the place it goes, and the text's digest. It has no entry in `retained_source_regions`. Everything else is still a copy of input bytes.
  - Validation accepts a written segment only when its text is a separator the result's profile declares (`MergeProfile::separators`), and never in a text merge.
  - `Tail` gains `text`, the separator its group is written with.
- **The caller chooses what two different additions at one place are.** `ThreeWayMergePolicy.concurrent_additions` is `conflict` (the default, and the behaviour so far) or `keep_both`: the different children two sides add at one place of an ordered group are both kept, ours first. A Gemfile where each side adds a gem at the same line merges with `keep_both` and conflicts without it. Any other value is an unsupported policy.
  - It applies to the groups a profile declares (a file's statements, a block's, an array's elements, a document's blocks). The lines of a text and the tokens of a line still conflict, so a method body both sides extend at one place does.
  - In the walk it is `MergeMode::ThreeWay { additions }` (`Additions::Conflict`, `Additions::KeepBoth`); `MergeMode::three_way()` is the default mode. **Breaking:** `MergeMode::ThreeWay` is no longer a unit variant.
  - The Git JSON conflict replay uses the request's policy.

- Add a Ruby profile for the recursive walk (`ruby_merge::profile::RUBY_PROFILE`, `ruby_merge::recursive::merge`) and the operation profile `kernel.ruby.statements.v1` (provider `kernel.ruby`, family `ruby`): Ruby `merge2` and `merge3` through `execute_operation`. One profile serves the Prism tree and the tree-sitter tree, and gives the same identities and conflict paths for both. Identities follow the `prism-merge` gem's signatures: a class, module and singleton class by what they name, with their members merged at every depth; a method by name and receiver; an assignment by what it assigns; a call by its method and first argument (`gem "rake"`), or by its receiver when it assigns (`spec.name = ...`), descending into its block. Both sides can add a method to one class, or change adjacent `gem` lines, where Git conflicts. The profile declares merges only. The operation catalog now lists twelve profiles.
  - A merge-only profile asks a parser for no optional channel, so a parser without an extension channel (Prism) is eligible for it.
  - **Known gaps:** a file's and a block's statements are ordered, so two sides that add different statements at one place conflict (two different gems added at one line of a Gemfile) unless the caller asks for `concurrent_additions: keep_both`. A method body is merged as lines. The gem's DSL signature generator and its `freeze` blocks are not ported. The separate `prism_merge::merge` compatibility API still uses the parity engine.

- Native node facts ride along on the normalized tree. A parser that holds a name as a value, not as a child with a span, reports it in the node's `metadata`; `ParsedResult::normalized_nodes` now carries text facts through under `tree_haver::NATIVE_FACTS` (`"native"`) instead of dropping them, and a merge profile reads one with `ProfileNode::fact`. The Prism provider reports `name` for methods, calls and assigned constants and variables. Before, a profile over the Prism tree could not tell which method a `DefNode` defines without going back to the raw Prism AST.

- Add a Markdown profile for the recursive walk (`markdown_merge::profile::MARKDOWN_PROFILE`, `markdown_merge::recursive::merge`) and the operation profile `kernel.markdown.sections.v1` (provider `kernel.markdown`, family `markdown`): Markdown `merge2` and `merge3` through `execute_operation`. A document and each section are ordered groups of blocks; a section is identified by the text of its ATX heading and descended into at every depth; a link reference definition is identified by its label. A section one side adds merges with a paragraph the other side adds directly above it, where Git conflicts, and a conflict is scoped to the section it is in. The profile declares merges only (`analyze` and `diff2` are refused). The operation catalog now lists eleven profiles.
  - **Known gaps:** groups are ordered, so two sides that add different blocks at one place conflict (as for Git). Lists, tables, quotes and code blocks are merged as lines. A setext heading does not open a section in the tree-sitter grammar. A renamed heading is a removed and an added section. `markdown_merge::merge_markdown*` are still the older engine.

- Add an RBS profile for the recursive walk (`rbs_merge::profile::RBS_PROFILE`, `rbs_merge::recursive::merge`) and the operation profile `kernel.rbs.declarations.v1` (provider `kernel.rbs`, family `rbs`): RBS `merge2` and `merge3` through `execute_operation`. A file is an unordered group of declarations identified by kind and name; classes, modules and interfaces are unordered groups of their members at every depth; a method is identified by its name and whether it is a singleton method, an attribute by its kind and name. Both sides can add a method to one class, or a declaration at the end, where Git conflicts. The profile declares merges only (`analyze` and `diff2` are refused). The operation catalog now lists ten profiles.
  - **Known gaps:** the overloads of one method are one text. A member moved across a `private`/`public` marker is not detected. The tree-sitter RBS grammar rejects a one-letter global (`$g`); such a file is merged as text with a warning. `rbs_merge::merge_rbs` is still the older engine.

- Add a TOML profile for the recursive walk (`toml_merge::profile::TOML_PROFILE`, `toml_merge::recursive::merge`). A document is an unordered group of its pairs and tables; a table is an unordered group of pairs; an inline table and an array are comma-separated groups, on one line or many; the elements of an array of tables pair by occurrence. Pairs of the document are ranked above its tables, so an added pair never lands inside a table. Both sides can add a pair to one table, or a table at the end, where Git conflicts.
  - `ChildGroupRule::opening` names kinds of children that are part of the line a node opens with, not members: the key in a table header, for a grammar that gives a table no body node.
  - **Known gaps:** `[a]` with `b = 1` and `a.b = 1` are different keys. `toml_merge::merge_toml` is still the older engine.

- Add the operation profile `kernel.toml.document.v1` (provider `kernel.toml`, family `toml`): TOML `merge2` and `merge3` through `execute_operation`, by the recursive walk. It declares merges only: TOML has no owner model, so `analyze` and `diff2` are refused with `operation.unsupported_requirements`. Input the parser rejects is merged as text with a `parse.rejected_merged_as_text` warning in `merge3`. The operation catalog now lists nine profiles.

- Add the recursive merge walk of the Recursive Merge Contract (spec slice 1056): `ast_merge::recursive_merge` merges two or three trees with one set of rules, descending into a node both sides changed instead of comparing it whole, and falling to lines and then words where a node has no structure. `ast_merge::merge_profile` builds those trees from tree_haver's normalized nodes and a declarative profile (which kinds hold children, how a child is identified, whether order matters). `go_merge::recursive::merge` is the first profile. A result is held to the same inputs merged as plain text and to two checks (the output parses; it holds no keyed child that neither side has), so it is never worse than a line merge. On 1,199 real two-sided Go merges it reproduces the committed result for 95% (a line merge: 94%; the declaration-level merge it will replace: 53%).

- The C and Go bindings can register a parser written in the host language. `RegisterParserHostPlugin` (Go) and `smc_register_parser_host_plugin` (C) take a named callback table, and core selects, validates and retires that parser exactly like one registered by `register_parser_host` from Ruby or Python. The Rust side is the new `ParserHostPlugin` and `HostPlugin` traits and `register_parser_host_plugin`.

### Changed

- **Breaking:** every merge in core is the recursive walk. The JSON, TOML, YAML, Markdown, plain-text and generic crates, the pest and pulldown-cmark backends, `ast-merge-git` and the `smorg` Git driver no longer have merge engines of their own. A template-only section, paragraph or entry goes after its template sibling instead of at the end.
- **Breaking:** the Git merge driver merges every supported family three-way. Go was merged two-way, without the base.
- **Breaking:** a merge reports the array policy `destination_preferred_array`, not `destination_wins_array`. It keeps every destination element and adds the ones only the template has.
- **Breaking:** `merge_markdown_three_way` and its backend variants return a `ThreeWayMergeResult`, with the conflicts of the walk.
- `ast-merge-git` honors `fallback_policy` for an input the parser rejects: `none` and `full-file` refuse it, any other policy merges it as text with a warning.

- The Rust `ruby_merge::merge_ruby` entry point and its delegated merge callers use the recursive Ruby profile. Template-only statements follow the walk’s placement rules, including top-level requires, while destination bytes stay in their original order.

- Built-in directory template sessions now use the recursive walk for Markdown, TOML, and Ruby, including the Gemfile profile for Bundler files.

- A JSON `merge3` no longer fails on what its dialect refuses though the parser accepted it (a comment in strict JSON, JSON5 syntax in JSONC). The files are merged as text, and a non-blocking `parse_error` warning (`json.strict_comment_rejected`, `json.dialect_rejected`) names the source. `merge2` still stops, as it does for input a parser rejects. A text merge is valid evidence when an input parse failed or such a warning names a source.

- **JSON and Git-JSON common merges are the recursive walk** (`kernel.json.nested.v1` `merge3` and `merge2`, `kernel.git.json.v1` `merge3`). The kernel's own JSON merge path, its edit-replay evidence and the Git conflict renderer behind it are removed.
  - Arrays merge element by element; before, an array was one value. Objects and arrays merge the same on one line or many. Both sides can add a member below the last one, and a removed last member takes its comma with it.
  - A conflict is the smallest member both sides changed, never smaller than a line, shown as scoped marker text with everything outside it merged. For `kernel.git.json.v1` the review uses the caller's marker width and labels, every conflict is rendered (overlapping and absent-side conflicts were unrenderable before), and theirs' changes outside a conflict are in the review (`outside_conflicts` is `merged`, was `ours-not-partially-merged`).
  - An input the parser rejects is merged as text with a `parse_error` warning (`parse.rejected_merged_as_text`) in `merge3`, instead of failing with `json.parse_rejected`. Through the Git merge driver that is a conflict (exit 1) where lines conflict, not an error (exit 2).
  - A name written twice pairs by occurrence in a merge instead of failing as ambiguous.
  - **Behaviour change:** a merge copies input bytes and writes none. What `merge2` adds keeps the incoming source's indentation; the old engine re-indented it. The render report is `source-plan` or `directional-source-plan` with `source_segments`, not `json-source-edits`; conflict codes are `merge.edit_edit`, `merge.delete_edit` and `merge.add_add`, not `json.structural_conflict`.
  - JSONC that uses JSON5-only syntax fails a merge with `json.dialect_rejected` (a parse error) instead of `json.analysis_rejected`.
  - Directional byte evidence (`ast_merge::directional_render::verify_directional_segments`) now accepts a copy of current bytes placed elsewhere; every current byte must still be kept once, in order.
  - **Not changed:** JSON `analyze` and `diff2` are still the owner model. `json_merge::merge_json_three_way`, `merge_json_source_preserving` and `ast_merge_git::merge3` (the CLI's untyped lane and the benchmark adapter) still run the older engine.
  - **Removed:** `json_merge::typed::{merge2, merge3, merge2_with_evidence, merge3_with_evidence, JsonMergeExecution}`, `json_merge::render_evidence`, `ast_merge_git::typed`.

- **Separators belong to the group** (`ast_merge::recursive_merge`, `ast_merge::merge_profile`; spec slice 1066). `ChildGroupRule::separator` names the token between two members (`,` in JSON). A member then ends where its text does, and the separator and the rest of its line are its `MergeNode::tail`, which the walk places: a member is the same member with or without a separator, every merged member another member follows has one, and a group ends with one only when the deciding side's does. A separator a member lacks is a copy of another member's, so the output is still only input bytes. A conflict that ends where a member does holds the rest of the member's line.
  - A `via` step starting with `>` hands a node's group over to the rule of the node it reaches, so a member is shaped by whatever its value is.
  - A group with no member is no longer one text child: the line that closes it is apart from what opens it, so both sides can add its first members. This holds for every family.
  - A separated group written on one line is merged member by member too (`MergeShape::Group::inline`). A conflict among its members is the whole node that holds them, so a conflict is still never smaller than a line.
  - `ChildGroupRule` gains `separator`, `MergeNode` gains `tail` and `MergeShape::Group` gains `inline`; all are new public fields.

- **A JSON merge profile for the recursive walk** (`json_merge::profile::JSON_PROFILE`, `json_merge::recursive::merge`). Objects are unordered groups of members keyed by name, arrays are ordered groups of elements identified by their text, at every depth, through the JSON and JSON5 grammars, whether written on one line or many.
  - **Known gaps:** separators on lines of their own can still make the group text. Several members on one line of a group written on several lines are one text child. In an array, an element one side removes next to an element the other side adds is a conflict, as in Git.

- **YAML common `merge3` is the recursive walk** (`kernel.yaml.native_mapping.v1`). The top-level owner merge (`yaml_merge::typed::merge_mapping_sources`) is removed.
  - Nested block mappings are merged entry by entry at every depth, through Psych and through tree-sitter; before, a nested value was one owner. Sequences, scalars and flow collections are text, merged by line and then by word.
  - Any YAML document merges: anchors, aliases, tags, complex keys, flow mappings at the root and several documents no longer fail as unsupported. A key written twice pairs by occurrence (`analysis.unsupported` is no longer produced by `merge3`).
  - A comment edited on one side beside an entry edited on the other merges; before, changed unowned layout was an error.
  - A conflict is the smallest entry both sides changed, never smaller than a line, and is offered for review as scoped marker text. An input the parser rejects is merged as text with a `parse_error` warning (`parse.rejected_merged_as_text`) instead of failing with `parse.rejected`.
  - **Not changed:** `merge_yaml_mapping` (the older native-merge entry point), YAML `analyze` and `diff2` are still the owner model. YAML has no `merge2`.
  - **Known gap:** on a final line with no line terminator, a side that adds a line below it changes that line, so it conflicts with an edit of that line, as in Git.
  - **Removed:** `yaml_merge::typed::merge_mapping_sources`.

- **A key and its value are one member** (`ast_merge::merge_profile`; spec slice 1065). `MergeProfile::pair_fields` names the key and value edges of a parser with no node for a mapping entry (Psych); the two are one member keyed by the key's text and shaped by the value. Trailing space in a member's span is no longer the member's.

- **Python common merges are the recursive walk** (`kernel.python.native_declarations.v1` `merge3` and `merge2`). The Python insertion planner (`python_merge::directional`) and the kernel's directional owner path are removed.
  - Any module merges through the common operations: imports, decorated definitions and other statements are identified by their text instead of being unsupported.
  - A function, a class and a single-name assignment share one namespace and are keyed by the NFKC-normalised name. With the tree-sitter tree, function and class bodies are merged statement by statement; the LibCST projection stops at the module's statements.
  - A conflict is the smallest node both sides changed, never smaller than a line. An input the parser rejects is merged as text with a `parse_error` warning (`merge3` only).
  - `merge2` no longer refuses reordered anchors (`merge2.plan_unsupported` is gone) and reports no `changes`; what it copied is in the render report's source segments.
  - **Behaviour change:** a comment directly above the first statement is that statement's, not a document header, so an incoming statement placed before it goes above the comment.
  - **Not changed:** `merge_python_declarations` (the older native-merge entry point), Python `analyze` and `diff2` are still the owner model.
  - **Removed:** `python_merge::directional`.

- **Lines the parser gave to no node are layout** (`ast_merge::merge_profile`; spec slice 1064). A parser that reports no comment nodes (LibCST) left comment lines owned by nothing, so an added statement could land between a statement and its comment. A line between members on which no node begins or ends is now owned as a comment line is. A byte order mark no longer makes a file's first member, and so the file, text.

- **Bash merges are the recursive walk, and only the walk** (`kernel.bash.owners.v1` `merge3` and `merge2`, `bash_merge::merge_bash_three_way`, every binding). The Bash owner merge, its unmanaged-source guard, its line-selection recovery and its insertion planner are removed.
  - Any script merges. A top-level command, loop or condition is a statement identified by its text; before, it was an unsupported construct and the merge failed.
  - A function body is merged statement by statement.
  - A conflict is the smallest node both sides changed, never smaller than a line, and is offered for review as scoped marker text. `bash.unmanaged_source_change` is no longer produced.
  - **Behaviour change:** removing a statement removes the comment directly above it and the comment on its line. Before, an inline comment of a removed assignment was promoted to a line of its own (`bash_merge3_inline_comment_owner_deletion`), and removing a commented function beside an edit elsewhere was a conflict. A comment separated from the statement by a blank line still stays.
  - An input the parser rejects is merged as text with a `parse_error` warning (`merge3` only).
  - `merge2` no longer refuses a reordered incoming source, a missing final newline or statements that share a line.
  - **Removed:** `bash_merge::directional`, `bash_merge::typed::{directional_owners, merge_analysis, merge_analysis_with_diagnostics, unmanaged_source_conflict, merge_documents, merge3, line_selection_postprocessor}`.
  - Not changed: Bash `analyze` and `diff2`.

- **Members that share a line no longer make their container text** (`ast_merge::merge_profile`; spec slice 1063). The shared line is one text child that holds each member's identity; the rest of the group keeps its structure. Without a base, a template-only child is not added when the destination holds its identity on a shared line, and a shared template line is not added when the destination has one of its members. A result that brings such a line together with one of its members is rejected. Applies to every family: `func f() {}; func g() {}` in Go, `fn f() {} fn g() {}` in Rust.

- **TypeScript and TSX merges are the recursive walk, and only the walk** (`kernel.typescript.owners.v1` `merge3` and `merge2`, `typescript_merge::merge_typescript_three_way`, `merge_typescript`, both backends, every binding). The TypeScript owner merge, its line-selection recovery and its insertion planner are removed.
  - Edits to separate declarators of one statement merge (`const first = 3, second = 4;`) instead of conflicting on the whole statement. A name added to an import merges with another edit of that import.
  - Class and interface members, namespace items and function statements are merged, not compared as one body.
  - A conflict is the smallest node both sides changed, never smaller than a line.
  - An input the parser rejects is merged as text with a `parse_error` warning (`merge3` only).
  - `merge2` no longer refuses when imports differ, the destination lacks a final newline, the template reorders shared items, or the destination is empty. It adds an import the incoming source brings, unless the current source already binds that name. A comment directly above an incoming item now travels with it, including above the first item.
  - **Removed:** `typescript_merge::directional`, `typescript_merge::typed::{merge3_owners, directional_owners, merge_documents, merge3, line_selection_postprocessor}`.
  - Not changed: TypeScript `analyze` and `diff2`.

- **Declared names in the recursive walk** (`ast_merge::merge_profile::MergeProfile::names`, `MergeNode::names`; spec slice 1062). A profile may say which names a keyed child declares among its siblings. Without a base, a template-only child that declares a name the destination declares under another key is not added. `identities_kept` rejects a result that brings two such children together, so a three-way merge of them is the text merge's result. TypeScript imports are the first use; the OXC provider now emits an import's local names.

- **Rust merges are the recursive walk, and only the walk** (`kernel.rust.owners.v1` `merge3` and `merge2`, `rust_merge::merge_rust_three_way`, `merge_rust`, both backends, every binding). The Rust owner merge, its membership guard, its owner-order conflict, its line-selection recovery and its insertion planner are removed.
  - Merges that were refused now succeed: an added or removed item with an edit elsewhere, a reorder on each side, a reorder with an addition between the moved items.
  - A conflict is the smallest node both sides changed, never smaller than a line, instead of the whole document or the whole item. `rust.membership_with_owner_edit`, `rust.crate_preamble_edit_edit` and `rust-owner-order-divergence` are no longer produced.
  - An input the parser rejects is merged as text with a `parse_error` warning (`merge3` only).
  - `merge2` adds a `use` the incoming source brings and no longer requires the imports to agree.
  - Blank lines a side wrote are kept: the gap above an added item with a leading comment is no longer dropped.
  - **Removed:** `rust_merge::directional`, `rust_merge::typed::{membership_conflict, merge_documents, merge3, line_selection_postprocessor}`.
  - Not changed: Rust `analyze` and `diff2`.

- **More layout rules in the recursive walk** (`ast_merge::recursive_merge`, `ast_merge::merge_profile`; spec slice 1061).
  - A group whose children are all keyed and unordered is merged by identity: a child that moved is the same child. Reorders that do not meet are both kept; where they meet, ours' order is kept.
  - A profile may name the comments that document a container (`MergeProfile::inner_comment`). They are a keyed child of their own and never part of the child below them.
  - A comment separated from a child by a blank line belongs to no child. A comment that begins on a child's last line is the child's to its end.
  - Blank lines that end a group are a gap with no child below it. The first child a group emits does not take a gap from a removed sibling above it.
  - Without a base, an unordered group keeps both sides' children even when some are not keyed.
  - `ast_merge::merge_profile::{merge_text, merge_text_two_way}` are the string facades for any profile.

- **The blank lines above a keyed child are a unit of their own in the recursive walk** (spec slice 1060; `ast_merge::recursive_merge::LeadGap`, `MergeNode::lead`). The profile builder no longer makes them part of the child below them, and the walk merges them three ways apart from it.
  - One side may change the gap while the other changes the child.
  - A child one side removed takes its gap with it; in a delete-versus-edit conflict the gap is inside the conflict.
  - A gap above a child's leading comment, directly below a keyed sibling, stays below that sibling when the child is removed.
  - A child one side alone added keeps the gap that followed it when the child now after it brings none, so two children added before the same sibling stay apart.
  - Not changed: unkeyed children keep the blank lines above them as part of them, and a two-way merge keeps every gap with its child.
  - `ast_merge::merge_profile::{parsed_merge_tree, merge_parsed}` walk parsed sources through any profile; `go_merge::recursive` uses them.

- **A merge profile can order the kinds of a group, and Go does** (`ast_merge::merge_profile::KindRule::rank`, `MergeNode::rank`). In a two-way merge a template-only child is moved, as little as possible, to sit after every destination child of a lower rank and before every one of a higher rank; destination children are never moved. Go ranks the package clause, then imports, then every other declaration. Without this a function the template has after a shared import landed between the destination's imports, which Go rejects and the tree-sitter grammar accepts. **`KindRule` and `MergeNode` gain a required `rank` field.**
- **`go_merge::merge_go` is the recursive walk** (the two-way string facade, used by `smorg`'s Go merge driver). It no longer rebuilds the file from its declarations: destination bytes are kept as they are, a function both sides hold is walked, and a template-only declaration goes after the template sibling before it instead of at the end of the file.

- **Go two-way merge is the recursive walk, and only the walk** (`kernel.go.owners.v1` `merge2`, `directional_merge: template-into-current`, every binding). The Go insertion planner is removed. Every current byte is still kept and the result contract is unchanged (`directional-source-plan`). What changes for callers:
  - Merges that were refused now succeed: an import the incoming source brings is added after the package clause, incoming and current may differ in their package clause or imports (the current ones are kept), the current source may order shared functions differently, and either side may lack a final newline.
  - A function both sources hold is walked instead of kept whole: a statement only the incoming source has is added to it. A line that differs stays the current source's line.
  - `verification.merge_decisions` replaces `verification.owner_classification`, and `changes` is no longer filled for `merge2`.
  - **Removed:** `go_merge::directional` (`owners`, `plan_insertions`).
  - Not changed: `select-incoming-exact`, Go `analyze` and `diff2`, and the other families' `merge2`.

- **The recursive walk's two-way mode places and pairs children by rule** (`ast_merge::recursive_merge`, `MergeMode::TwoWay`).
  - A template-only child follows the paired template sibling before it, once the destination has reached that sibling and every paired sibling before it. It used to be dropped whenever the destination also had children of its own in the same stretch.
  - A keyed child the destination moved is paired with the template's by identity; the destination's order is kept.
  - A line is never mixed from two sides: it is the preferred side's line, whole.
  - A child that began a line in its own revision begins one in the output, so a file without a final newline no longer glues two declarations together.

- **Go three-way merge no longer fails when the parser rejects an input** (`kernel.go.owners.v1` `merge3`, `go_merge::merge_go_three_way`, every binding). The three files are merged as text instead, as Git would, and the result says so:
  - one non-blocking `parse_error` warning per rejected input (`parse.rejected_merged_as_text`), and `verification.floor: input_has_no_structure`;
  - a clean result has `render_report.strategy: text-source-plan`, `verification.output_reparsed: false`, no `structural_equivalence` and no `output_parse`. **A caller that needs a parsed output must check `output_reparsed`**; `ok` alone no longer implies it for Go `merge3`;
  - conflicts and `conflicted_output` are reported as for any other Go merge.
  - The result contract accepts an `ok` merge without a parsed output only in this shape, and only when an input parse was rejected.
  - Not changed: `analyze`, `diff2` and `merge2` still reject an unparsed input, as do the other families.

- **Go three-way merge is the recursive walk, and only the walk** (`kernel.go.owners.v1` `merge3`, `go_merge::merge_go_three_way`, every binding). The declaration-level owner merge, the Go membership guard and the line-selection recovery are removed for Go. What changes for callers:
  - Changes inside one declaration merge: both sides editing different statements of a function, adding different members to one `import`, `var`, `const` or `type` block, a package rename on one side and code changes on the other.
  - A conflict is scoped to the line or child where it was decided. `conflicts[].subject.structural_path` names it, each alternative carries exact regions (or `absent`), `classification.level` and `classification.kind` say where and what, and `localization.status` is `exact`.
  - `conflicted_output` is the merged text with one marker block per conflict in place; everything outside the blocks is merged (`render_report.strategy: scoped-conflict-review`, `outside_conflicts: merged`, `conflict_blocks`). It used to be ours with the conflicting declarations marked.
  - `verification.merge_decisions` and `verification.floor` replace `verification.owner_classification`. The `go.membership_with_owner_edit` conflict is no longer produced.
  - **Removed from `go_merge::typed`:** `merge3`, `merge_documents`, `membership_conflict`, `line_selection_postprocessor`, `source_line_analysis`, `GoMergeExecution`. Use `go_merge::recursive::merge`.
  - Not changed: Go `analyze`, `diff2` and `merge2` still use the owner model, and the other families still use the declaration-level merge.

- **Go owner identities change for grouped imports** (`kernel.go.owners.v1`). Each spec in an `import ( … )` block is now its own owner, with the identity the same import has outside a block (`/import:None:"os"`), and the `import (` and `)` lines are the owners `/import_block:N:open` and `/import_block:N:close`. A three-way merge therefore unions the imports both sides added, and an import change no longer conflicts with an edit elsewhere in the file. In 677 real merge commits the committed import list was the union of both sides in 408 of 409 files; core conflicted on all of them before. A block written on shared lines (`import ("a"; "b")`) keeps the single `/import_group:[…]` owner.

- Generate the bindings with alef 1.1.0 (was 1.0.3). **C and Go callers must rebuild against the new header:** the C types lose their doubled prefix (`SMCSmcParserHostPluginVTable` is now `SmcParserHostPluginVTable`, `SMCAlefHandle` is now `SmcHandle`), and each callback table starts with a `struct_size` field that the caller sets to the table's size. The Ruby and Python APIs are unchanged. The Node binding's async functions can take an `AbortSignal`.

### Deprecated

### Removed

- **Breaking: the merge engines the recursive walk replaced are gone.** From `ast-merge`: `merge_source_preserving_owners`, `merge_source_preserving_owners_with_evidence`, `unmanaged_source_fingerprint`, `render_directional_owners`, `render_line_selected_output`, `recover_with_line_selection`, and the modules `sequence_merge`, `owner_merge2`, `typed_merge2` and `typed_merge`. From `prism-merge`: `prism_merge::merge`, an unfinished port of the Ruby gem's merge that nothing called.
  - The error types of `typed_merge` (`NativeMergeError`, `NativeAnalysisError`, `NativeAnalysisFailure`, `NativeAnalysisFailureKind`) are now in `ast_merge::native_analysis`. `SourcePreservingOwner` and `SourcePreservingOwnerDocument` stay at the crate root.
  - To migrate: merge with `ast_merge::merge_profile` and the family's profile, or through `structuredmerge-core`.

- **Breaking:** remove `merge3_json`, `merge_json_source_preserving`, the `*_source_preserving` Markdown functions and `structuredmerge_core::native_conflict_projection`. Use `merge3`, `merge_json` and `merge_markdown`.

- **Breaking: `merge_python_declarations` and `merge_yaml_mapping` are removed**, with `merge_python_declarations_controlled`, `merge_yaml_mapping_controlled` and the `NativeMergeResult` and `RetainedSourceSegment` types, from core and from the Ruby, Python, Node, Go and C bindings. They ran the old owner model beside the recursive walk. `execute_operation` (`merge3`) is the one merge entry point and covers the same merges.
  - To migrate: build an operation request for `merge3` with the three sources and call `execute_operation` or `execute_operation_controlled`. `output`, `conflicts` and `diagnostics` are on its result; the bytes each revision contributed are the render report's `source_segments`.
  - What differs: a parser fault, an invalid batch, a missing parser, a deadline or a cancellation that happens during the merge is a failed result with one diagnostic (`parser.provider_fault`, `parser.invalid_batch`, `selection.no_parser`, `execution.deadline_exceeded`, `execution.cancelled`), not `input_failure`/`verification_failure` fields or a raised error. A deadline already spent, a cancelled control or an exceeded input budget before dispatch still raises.
  - `native_merge_profiles` now names `execute_operation` as each profile's entry point and describes what the walk merges.
  - The ten `python_native_merge` and `yaml_native_merge` shared fixtures are removed with them.

### Fixed

- A parser that fails while a merged result is being verified is not asked a second time. The fault was reported, but the parser had been called again for the text baseline first.

- The Python installed-artifact CI job checks out the shared fixtures: the kernel test that holds Python merges to them could not find them there and failed.

- The generated Ruby and Python tests for four Rust fixtures (`rust_merge3_guard`, `rust_merge3_guard_shortcut`, `rust_merge2_use_rejected`, `rust_merge3_malformed_owner`) still expected the removed owner merge to refuse, and failed the installed-artifact jobs. The fixtures and generated tests now expect the walk's merges, and the kernel tests hold Rust and TypeScript merges to every shared fixture's `ok`, `output` and conflict count.

- Two-way merges in the recursive walk: a template-only child with no sibling above it is placed below the comment the destination opens with, not above it, and a template's first child added after a destination that does not end its last line starts a new line instead of joining it.

- CI downloads the tree-sitter grammar bundle once per job before the suites that need it, retries failed downloads and prints the loader's own error. Failed downloads used to surface as unrelated `selection.no_parser` test failures.

- Go three-way merges keep the blank lines before a declaration added on one side when the other side added a declaration at the same place. The blank lines before a declaration belong to it, and the merge now follows that in this case too; it used to join the two additions with no blank line between them.

### Security

## [0.6.0] - 2026-12-24

### Added

- Add experimental `smorg impact` to compare dependency versions against Ruby, Rust and TypeScript consumers and report affected calls and analysis gaps in text or JSON. The Ruby model resolves constants, inheritance, mixins, aliases, visibility and generated methods, follows changes through helper calls, load-time code and the calls Ruby makes on its own, and shares its report format and contract cases with `smorg-rb impact`. Rust and TypeScript support is syntactic.
- Show the StructuredMerge logo at the top of the root README and every hand-written crate README, as the Ruby implementation does.
- Document every crate: each crate README now has a synopsis, configuration notes and a usage example, and READMEs were added for `ast-crispr`, `ast-merge-git`, `bash-merge`, `rbs-merge`, `smorg`, `structuredmerge-core-py` and `ingest_observation`. The READMEs are also the crate-level rustdoc, so their examples run as doctests and docs.rs has a front page.
- `smorg impact` types a receiver through what methods return and what constructors are given. A method whose body ends in `Const.new(...)` (also memoized as `@x ||= Const.new(...)`) returns a `Const`, so `client.auth_code.get_token` resolves when `client` and `auth_code` are such methods. An instance variable set from an `initialize` parameter holds the class every construction passes (`Strategy.new(self)`). Anything that could put another object there (an early `return`, a `rescue`, an attribute writer, a reassigned parameter, a subclass `initialize`, a construction with another or unknown argument) leaves the receiver untyped, as before.
- `smorg impact` matches a bare Ruby call inside a block to a dependency method when exactly one has that name and the consumer defines none, as with `skip_for` or `raise_error` in an RSpec example. The finding is marked `likely: matched by name only`, has `matched_by: "name"`, and never reads as BREAKING.
- `smorg impact` follows Ruby `require` and `require_relative` of literal paths: changed load-time code in a file the consumer loads is reported under `load_time_required`, apart from code it does not load.
- `smorg impact` reports a Ruby dependency file that starts or stops requiring a library outside the dependency, under the new check `requires_changed`.
- `smorg impact` reads the block of a Ruby `Class.new` or `Module.new` as the body of a class or module: what it extends, includes and inherits is followed, so a macro called in the block and the methods it defines resolve to the dependency. Outside a method only; inside one the block is read as before.
- `smorg impact` resolves RSpec's `described_class` to the class its example group describes, and follows a Ruby local that holds a class (`klass = Dep::Base`, `sub = Class.new(Dep::Base)`), so calls on them and on `.new` of them are checked against the dependency where they were only matched by name.
- `smorg impact` follows a literal Ruby `autoload` to its file when the consumer or a loaded file uses the constant. `autoload` was not read before.
- `smorg impact --api --before PATH --after PATH [--internal NAMESPACE]...` reports what changed in a Ruby library's public API between two versions, with no consumer. Each fact has a kind: `removed`, `added`, `kind_changed` (a class became a module, for one), `visibility_restricted`, `visibility_loosened`, `signature_narrowed`, `signature_widened`, `signature_changed` (compatibility cannot be shown), `default_changed`, `value_changed`, `body_changed`, `load_time_changed`, `ancestor_added`, `ancestor_removed`, `deprecated`, `dynamic_definition_changed`, `file_added`, `file_removed`. Public means visible in Ruby and not hidden by `private_constant`, `@api private`, `@private`, `:nodoc:` or `--internal`. What a class inherits counts as its own, so moving a method to a parent is not a removal, and a change to the arguments of `new` is reported on `#initialize`. The facts are neutral: which kind calls for which version bump is the caller's policy.

### Changed

- CI and the publish workflow fail when `Cargo.lock` holds a crate that is yanked, differs from the crates.io index or has a known vulnerability (`workspace-scripts/check_locked_crates.py`).
- [kc] alef-1-0-1: Upgrade `alef` from `1.0.0` to `1.0.1` (with the reviewed GitHub-published checksum) and regenerate bindings, docs, e2e suites, and test apps for `0.6.0`.
- Promote `ruby-prism` to the Ruby provider in `contracts/PARSER_PROMOTION_EVIDENCE.md`. Ruby merging stays on tree-sitter in `ruby-merge` until it is ported to `prism-merge`.
- `smorg impact` reads Ruby with Prism, the parser Ruby itself ships, in the new `prism-merge` crate (the counterpart of the `prism-merge` gem). Files the tree-sitter grammar rejected (in `parser`, `rubocop`, `rubocop-ast`, `dry-core`, `dry-schema`, `dry-types` and `pry`) are now analyzed, and the Rust and Ruby analyzers agree on all 86 dependency upgrades swept. The tree-sitter extractor stays in `ruby_merge::impact` as a best-effort fallback: `smorg` built with `--no-default-features` (no C compiler or libclang needed) uses it and says so on stderr. Prism is a TreeHaver parser provider (`prism_merge::PrismProvider`), and `smorg impact` picks its Ruby backend through TreeHaver's parse service with the ordered preference `prism`, then `kreuzberg-language-pack`. `TREE_HAVER_BACKEND` names the backend to use instead, as in the Ruby `tree_haver` (`tree_haver::requested_backend_id`).
- `smorg impact` reports findings in four levels: what breaks, what changed, what could not be checked and what was ruled out. The verdict now comes from the calls the model resolved; what could not be checked is listed and no longer makes the verdict UNKNOWN. `--strict` and the new `strict_verdict` JSON field keep the old rule. The JSON report gains `strict_verdict` and `findings`.
- `smorg impact` follows methods, classes and constants declared inside class-body and top-level conditionals as declarations. A change to one no longer counts as changed load-time code.
- `smorg impact` names load-time code only for classes the consumer reaches, counts the rest in one finding, and names the file whose load-time code changed.
- Reduce the root README to an inventory with short feature pointers that deep-link to the crate READMEs. The `smorg` command reference and the dependency impact analysis guide moved to `crates/smorg-rs/README.md`.
- Move the `structuredmerge-core` implementation status notes from its README to `crates/structuredmerge-core/STATUS.md`.
- `kettle-rusty` no longer renders "Compatible with Rust unknown." for a manifest without `rust-version`.
- `smorg impact` reports calls on receivers of unknown type to operators and conversions (`==`, `<<`, `[]`, `to_s` and the like) as one unchecked finding, not one per name.
- `smorg impact` reports each thing it cannot follow in a dependency once, naming up to three of the consumer's calls that lead to it, where it used to repeat the note for every such call. The note now starts with the dispatch site: `dynamic dispatch (send) at lib/dep.rb:2 may reach changed code: called through Dep.one, Dep.two`.
- `smorg impact` reports a module that generates methods once for each name called on it, with a count of the call sites, where it used to repeat the note for every call site.
- `smorg impact` reports Ruby load-time code the consumer runs as a change in behaviour, not as something unchecked: a changed class body or top-level statement in a class the consumer reaches or a file it requires now makes the verdict BEHAVIORAL, with and without `--strict`. An upgrade that was SAFE with such a note is now BEHAVIORAL.
- `smorg impact` rules out a Ruby load-time change in a file the consumer does not load, when every load can be read. It stays unchecked when the consumer requires nothing of the dependency by name, calls `Bundler.require`, or loads a file that loads others by a computed name (a computed `require`, `load` or `autoload`, Zeitwerk, or a computed `const_get` beside an `autoload`). The tree-sitter fallback rules nothing out.
- `smorg impact` rules out what a Ruby dependency could only do through another library: when the consumer neither requires nor names it, its load-time changes, changed requires, and name matches on untyped receivers no longer make `--strict` answer UNKNOWN. Each such finding says so. The doubt stays when the consumer calls `Bundler.require` or loads by a computed name, reads a global the dependency assigns, or when the dependency changed something at top level, in a class Ruby defines, or in a class the consumer declares.
- `smorg impact` rules out more of what an untouched Ruby dependency cannot do: a changed method or constant at top level, in a class Ruby defines, or in a class the consumer declares keeps the doubt only when the consumer could meet it. That is when the consumer writes its name, computes a method name (`send`), or Ruby calls it itself (an operator, `to_s`, `each`, `initialize`, `require` and the like). A dependency that patches `String` with a method the consumer never calls no longer makes `--strict` answer UNKNOWN.

### Removed

- [kc] publish-drop-macos-runners: Remove `macos-15` (`macos-arm64`) jobs from `.github/workflows/publish.yml` so GitHub macOS runner starvation cannot block releases.

### Fixed

- `smorg impact` reports BREAKING for `A.new` when a Ruby dependency turns the class `A` into a module or makes its `new` private. Both read as SAFE.
- `smorg impact` reports a change in what `protected_method_defined?` and the like answer when a method moves between `private` and `protected`.
- `smorg impact` follows the mixins a module applies from its `included`, `extended` or `prepended` hook (`base.extend(ClassMethods)`), the `ClassMethods` of an `ActiveSupport::Concern`, and mixins applied from outside a class body (`Const.extend(Mod)`, `Const.class_eval { extend Mod }`). A change to a method reached only this way was reported as SAFE.
- `smorg impact` no longer treats `include`, `extend`, `prepend` and `class_eval` on a class as calls that might run its conversion methods.
- `smorg impact` counts the top-level code of a file as reached only when that file declares something the consumer reaches. It was listed as reached whenever any file was.
- `smorg impact` no longer reports a change when a Ruby or TypeScript string only switches between single and double quotes. `smorg-rb impact` already did not.
- `smorg impact` no longer reports a change when Ruby code only switches between `body if condition` and an `if` block holding the same single statement (likewise `unless`). `smorg-rb impact` already did not.
- `ruby-merge` treats `# :nocov: reason` as a coverage directive, not as documentation, as SimpleCov does.
- `smorg impact` no longer reports a change when a Ruby method only switches between `def name = expression` and the block form, or between `and`, `or`, `not` and `&&`, `||`, `!` with the same grouping. `smorg-rb impact` already did not.
- `smorg impact` no longer reports BREAKING when a Ruby dependency stops reopening a class Ruby itself defines (`Date`, `String`, `Regexp` and the like). The methods it added there are still reported as removed.
- `smorg impact` no longer reports that `send` may reach changed code when no method changed. A release that only bumps a version constant now reads SAFE with `--strict`.
- `smorg impact` no longer reports a Ruby `method`, `public_method`, `instance_method` or `public_instance_method` lookup as possibly reaching changed code when no method changed.
- `smorg impact` lists unresolved-receiver notes in the same order as `smorg-rb impact`.
- `smorg impact` no longer counts the top-level code of a Ruby file as reached because the file reopens a namespace the consumer got from a file it requires. A file the consumer is not seen to load now counts only for what no loaded file declares.
- `smorg impact` reads a load path anchored at `__dir__` (`load "#{__dir__}/lib/version.rb"`) as a file beside the one that loads it. It counted as a load by a computed name.
- `smorg impact` no longer answers SAFE when a Ruby dependency changed, added or removed a `method_missing` that may answer a consumer call on a receiver of unknown type. Such calls are now one unchecked finding, UNKNOWN under `--strict`. A changed `respond_to_missing?` does the same for `respond_to?`.

### Security

- Update the locked crates with published advisories, among them `serde_json` (RUSTSEC-2026-0650: parsing untrusted JSON can overflow the stack), `rustls-webpki`, `webpki-roots`, `rustix` and `zstd-safe`, all of which are built into the `smorg` executable. Replace the yanked `serde` 1.0.229 and `pin-project-lite` 0.2.17.

## [0.5.1] - 2026-12-23

### Added

### Changed

- [kc] tree-sitter-language-pack-2-2-0-alef-1-0-0: Upgrade `tree-sitter-language-pack` to `2.2.0` (pinned `=2.2.0`, plus `packages/ruby/Gemfile.lock`) and `alef` to `1.0.0` (with the reviewed GitHub-published checksum), regenerating bindings, docs, e2e suites, and test apps, and recording the Python API baseline for Alef 1.0.0's internal `_alef_to_bytes` helper.
- [kc] macos-manual-only-ci: Move `macos-15` Python and Ruby artifact checks out of `.github/workflows/current.yml` into a manual-only (`workflow_dispatch`) `.github/workflows/macos.yml` workflow so GitHub macOS runner starvation does not stall pushes to `main` or PRs. Release builds in `publish.yml` still build macOS artifacts.

### Deprecated

### Removed

### Fixed

- [kc] pin-bump-pull-request: The `Pin bump` workflow can open its pull request again: it ignores the git hooks `alef all` installs, and reports a missing `PIN_BUMP_TOKEN` before trying to push workflow edits. Drop `alef verify --exit-code`, a no-op that alef 1.0.0 removed.

### Security

## [0.5.0] - 2026-12-06

### Added

- [kc] kettle-rusty-workspace: Move the `kettle-rusty` crate into the `structuredmerge` workspace, relicense it to MIT, and add it to the release inventory.

### Changed

- [kc] tree-sitter-language-pack-2-0-0: Upgrade the Rust Tree-sitter Language Pack to `2.0.0` (pinned `=2.0.0`), adapt `tree-haver` to TSLP 2.0.0's explicit `Pack` API (`Pack::with_config`, `Pack::has_parser`, `Pack::parser`, `Pack::process`), and bump `polylint` to `0.37.1`.

### Removed

- [kc] drop-intel-macos: Drop Intel macOS (`x86_64-darwin` / `macos-15-intel`) from CI and release workflows because `tree-sitter-language-pack` `2.0.0` no longer publishes prebuilt Intel macOS grammar bundles.

## [0.4.0] - 2026-12-02

### Changed

- [kc] tree-sitter-language-pack-1-28-0: Upgrade the Rust Tree-sitter Language Pack to 1.28.0 (pinned `=1.28.0`) and alef to 0.132.8 (with the reviewed GitHub-published checksum), regenerating bindings, docs, e2e suites, and test apps with the new alef.

- [kc] mit-relicense: Relicense the StructuredMerge core engine — every crate, the Ruby gem, the Python package, the Go package, and the `smorg` CLI — from dual `AGPL-3.0-only OR PolyForm-Small-Business-1.0.0` to plain MIT, per the locked 2026-10-03 licensing decision. The hosted control plane (`structuredmerge/api`) is unaffected and stays closed source. Published 0.3.0 artifacts retain their original dual license; the MIT terms take effect with the next release built from this tree.

## [0.3.0] - 2026-11-25

### Added

- [kc] scheduled-pin-bump: Add the `Pin bump` workflow (every six hours) and `workspace-scripts/bump_pins.sh`, which move every tree-sitter-language-pack, alef and polylint pin to the latest release (cargo regenerates `Cargo.lock`; the alef checksum comes from GitHub's published digest), regenerate alef output, run the gates, and open or update a pull request (a draft when a gate fails and needs a human).

### Changed

- [kc] tree-sitter-language-pack-1-27-3: Upgrade the Rust Tree-sitter Language Pack to 1.27.3 (pinned `=1.27.3`); ships with the next release.

- [kc] native-rust-node-shape: **Breaking.** Consume the tree-sitter-rust 1.27 node shape natively and remove the 0.2.3 projection shim: an item owns its outer attributes and doc comments (an `attributes` child), doc comments end at column 0 of the next row, and the pieces of a comment (`doc_comment` payload) are tokens, not comments. The node kinds and spans exposed by tree-haver for Rust change accordingly.

- [kc] source-span-last-line: Add `SourceSpan::last_line` (also exposed in the Ruby, Python and Go bindings), replacing three copies of the newline-inclusive end-line logic.

- [kc] named-owner-leading-containers: Add `NamedOwnerProjectionPolicy::leading_container_kinds`: comments inside an owner's leading container (Rust: `attributes`) are that owner's attached comments.

- [kc] rust-test-attribute-merge: A `#[test]`-prefixed item now merges on tree-sitter (it was rejected); `rust-merge` tracks `line_outer_doc_comment` and `block_outer_doc_comment` as comments.

### Deprecated

### Removed

### Fixed

- [kc] alef-clean-generation: `alef all --clean` is now a fixed point: the Ruby extension is committed from the clean generation and `poly.toml` (user-owned) no longer carries Alef's stamp.

- [kc] pins-gate-github-auth: The pin gate authenticates GitHub API calls (`GITHUB_TOKEN`/`GH_TOKEN`, falling back to `gh api`) instead of hitting the anonymous rate limit.

- [kc] actions-sha-pinned: Pin `ruby/setup-ruby` to a commit SHA (v1.344.0), as the repository requires, and test that every workflow action is SHA-pinned.

### Security

## [0.2.3] - 2026-11-24

### Added

- [kc] latest-pins-gate: Add `workspace-scripts/check_latest_pins.py`, which fails the publish validation unless every tree-sitter-language-pack and Alef pin (Cargo.toml, Cargo.lock, workflow cache paths, alef.toml, alef-version, publish.yml) is the latest release and every crate requirement is an exact `=` pin; `--write` rewrites all sites.

### Changed

- [kc] upgrade-tslp-1.27.2: Upgrade the Rust Tree-sitter Language Pack to 1.27.2 and pin it exactly (`=1.27.2`) so source-gem builds, which ship no Cargo.lock, can no longer resolve a newer crate than the one this repository was tested against.

- [kc] upgrade-alef-0132-6: Upgrade Alef to 0.132.6 (reviewed Linux checksum added) and regenerate the polyglot bindings, docs and e2e suites.

### Deprecated

### Removed

### Fixed

- [kc] rust-grammar-projection: Normalize the tree-sitter-rust 1.27 node shape at the tree-sitter projection boundary (outer attributes and doc comments hoisted back in front of their item, doc comments reported as line/block comments ending on their own line, items starting at their first own token) so owner ownership, comment attachment and layout behave identically across grammar revisions.

- [kc] rust-trait-alias-fixture: The shared Rust trait alias fixture now records that the tree-sitter Rust grammar accepts trait aliases.

## [0.2.2] - 2026-11-21

### Added

### Changed

- [kc] kettle-deps-floor: Update dependency floors:
  - kettle-dev (>= 3.1.27 -> >= 3.1.29)
  - stone_checksums (>= 1.0.9 -> >= 1.0.11)

- [kc] upgrade-alef-tslp: Upgrade Alef to 0.129.0 and Rust Tree-sitter Language Pack to 1.25.2; regenerate the polyglot bindings.

- [kc] upgrade-alef-0132: Upgrade Alef to 0.132.0 (reviewed Linux checksum added) and regenerate the polyglot bindings, dropping unused tokio/ahash/pyo3-async-runtimes dependencies from the FFI and Python crates.

### Deprecated

### Removed

### Fixed

- [kc] release-tag-preflight: Fix the Rust release script's remote tag check, which keyed its `ls-remote` map by commit instead of ref and so rejected any tag that already existed on the remote.

- [kc] ruby-source-gem-files: Package `version_gem.rb` and `sig/structuredmerge_core.rbs` in the Ruby source gem so it matches the reviewed typed API baseline; install pytest for the CLI manifest tests and retry maturin installs in the publish workflow.

- [kc] verify-cratesio-fixtures: Check out the canonical fixtures beside the kernel in the crates.io installation verification job so the CLI manifest tests can read them.

- [kc] cargo-warnings: Inherit `[workspace.lints]` in every crate and keep Cargo manifest warnings non-fatal in the publish workflow (Cargo 1.100 added manifest lints).

- [kc] publish-validate-pytest: Install pytest in the publish workflow's validate job so release manifest tests can import it.

### Security

## [0.2.1] - 2026-11-08

- TAG: [v0.2.1][0.2.1t]
- COVERAGE: 99.02% -- 101/102 lines in 4 files
- BRANCH COVERAGE: 66.67% -- 10/15 branches in 4 files
- 83.87% documented

### Fixed

- **Generated Ruby trait bridges no longer rebind already-owned callback parameters.** The Magnus generator now emits ownership conversions only for borrowed inputs on synchronous callbacks, while retaining the renamed owned bindings required by asynchronous callbacks; generated Ruby code no longer triggers redundant-local Clippy errors.

- **Generated Ruby data enums preserve boxed core payloads.** Magnus now keeps the core `Box<T>` shape in binding enums and boxes/unboxes symmetrically in constructors and conversions, preventing large-enum Clippy failures without changing Ruby payload accessors.

- [kc] bash-typed-unsafe-owner-range-diagnostics: Preserve unsafe Bash owner-range failures as a stable source diagnostic in typed-core analysis and merge3.

### Changed

- Upgrade Tree-sitter Language Pack to 1.25.0 and align cached grammar verification paths with the lockfile.

- Raise the Python package floor to 3.11 (abi3-py311 wheels, `StrEnum` options) and the RuboCop target to Ruby 3.3, matching the generator minimums in Alef 0.128.0 and the already-declared `required_ruby_version >= 3.3.0`; the hosted minimum-runtime job moves from Python 3.10 to 3.11.

- Upgrade Alef to 0.128.0 and regenerate the polyglot bindings, package scaffolds and fixture consumers; reviewed Ruby and Python API signatures are unchanged.

- Point kernel crate metadata and new artifact provenance at structuredmerge/structuredmerge; remove kettle-rusty from this repository’s release inventory while accepting pre-split registry metadata.

- Use upstream Alef 0.89.0, preserve generated Ruby API compatibility, include dual-license texts in generated packages, generate platform linker configuration, and track the kernel Cargo dependency lock.

- Build Ruby platform extensions without forced libruby linkage and inspect packaged Linux/macOS libraries before accepting artifacts.

- Correct benchmark candidate provenance to the kernel repository and provide a runtime-only bundle for the retained Slice 1023 harness without the prototype host gem.

- Return unsupported native analysis as typed error results with role-specific rejection records and all validated input parses, preserving the older internal Rust error entry point.

- Return typed input parser-selection and provider failures from native merge operations while retaining request/resource/cancellation errors and the existing parse_sources exception API.

- Record ast-crispr and ast-template consumers as migrated on local Ruby main after revalidating their typed adapters against the current installed core gem; remaining release and downstream gates stay explicit.

- Rename the kernel CLI crate to smorg and ship the smorg executable alongside the retained smorg-rs compatibility alias; existing Git-driver defaults remain unchanged.

- Retire the prototype Ruby publication workflow and convert the kernel package job/task to non-publishing typed-core exports with integrity checks; retain independent installed tests and legacy regression sources.

- Run the installed typed-core Ruby artifact gate across the six Ruby/platform CI combinations while retaining a separately labeled legacy checkout regression matrix.

- Expand installed Python core artifact CI to Linux, macOS and Windows x64/ARM64 targets, retain Python 3.10 minimum-runtime coverage, and resolve exactly one wheel without shell-dependent wildcard expansion.

- Install the Windows Ruby GNU target for the repository-selected Rust toolchain before typed and legacy extension builds, instead of installing it only for stable.

- Preserve reviewed source bytes in Windows Ruby CI checkouts so installed-artifact API hashes remain platform-independent.

- Keep conflict-review and provider-inventory regression assertions clean under strict workspace Clippy without redundant casts or singleton clones.

- Provision the installed CLI JSON grammar in a separate bounded cold-cache step before real-Git gates, preserving the strict merge file limit and cleaning disposable caches.

### Added

- Publish and enforce exact provider selection: unavailable explicit provider
  IDs fail closed even when another parser or workflow host is registered, and
  the capability manifest declares that implicit provider fallback is disabled.
- Expose a deterministic, versioned capability manifest from the generated
  bundle so callers can distinguish compiled merge operations, on-demand
  parser factories, and currently registered host providers before selection.
- Measure packaged Ruby cold install, cold start, native TSLP parser load, and
  first merge paths in CI, retaining correctness-checked structured evidence
  without imposing noisy runner-dependent timing thresholds.
- Classify `.json5` template targets as the JSON family with the JSON5 dialect,
  follow fixture-owned synthetic action pins in YAML synchronization tests, and
  recognize the portable benchmark contract's new merge2 gold case.
- Add a checked-in Ruby API/native ABI contract and require both local and
  isolated packaged bindings to match it; reproduce Alef's generated tree
  twice from clean inputs to reject generated drift and untracked output.
- Exercise every declared Ruby native platform in CI, build and install the
  Linux platform gem in isolation, and emit a content-addressed artifact
  provenance manifest, including the exact temporary Alef fork revision used
  for packaging until its platform-metadata fix is released.
- Define the production package boundaries for the Rust kernel, compile-time
  provider bundles, generated Ruby artifact, and host-native provider adapters.
- Promote the Alef Ruby binding configuration to the canonical `alef.toml`,
  complete its generated README and API-reference surface, and gate both Alef
  freshness and Ruby 3.2/4.0 binding tests in CI.
- Add a shared source-preserving top-level declaration merge kernel.
- Add fail-closed, source-preserving TypeScript and TSX three-way merging through
  TreeHaver's normalized TSLP parser interface.
- Expose the TypeScript three-way provider through the benchmark adapter without
  claiming source-preserving two-way support.
- Add a validated TreeHaver normalized-tree index so format providers share
  fail-closed node lookup, root validation, child traversal, and descendant search.
- Share parser diagnostic conversion and role-attributed three-way parse failure
  construction from `ast-merge` instead of redefining them in format providers.
- Route Go analysis through TreeHaver's normalized TSLP parser and add a
  fail-closed, source-preserving top-level function three-way merge provider.
- Route Rust analysis through TreeHaver's normalized TSLP parser and add a
  fail-closed, source-preserving top-level function three-way merge provider;
  keep the spanless native `syn` backend explicitly unsupported for merging.
- Add a thin Bash provider that projects top-level function ownership from
  TreeHaver's normalized TSLP AST and reuses the shared source-preserving
  declaration kernel for fail-closed three-way merges.
- Add a shared normalized-tree projection for strict, uniquely named top-level
  owners so language providers can reuse one source-range and identity contract.
- Add an experimental generic TreeHaver/TSLP provider for languages without a
  dedicated substrate, limited to exact-layout three-way merges of uniquely
  named top-level owners and explicit fail-closed behavior everywhere else.
- Advertise Python as the first reviewed generic-provider combination through
  the Rust benchmark adapter without claiming generic two-way support.
- Route the Bash provider through the shared normalized named-owner projection
  without broadening its top-level-function-only merge contract.
- Route Go's three-way function ownership through the same shared projection
  while retaining Go-specific import and declaration behavior in its substrate.
- Route Rust-language three-way function ownership through the shared
  projection while preserving its separate TSLP and native analysis contracts.
- Route TypeScript and TSX three-way declaration ownership through the shared
  projection, including the existing export and ambient wrapper policy.

- Add the kettle-rusty plan/apply CLI with human-readable and JSON reports.

- Expose packaged Rust project template inventory planning and application through kettle-rusty.

- Expose TypeScript analysis and source-preserving merge3 through the experimental Ruby host boundary.

- Expose an opt-in TypeScript RustHostProvider for host-backed analyze, merge2, and merge3 operations.

- Expose kettle-rusty README style planning and application through the CLI.

- Include sorted Cargo runtime and development dependency names in kettle-rusty discovery facts.

- Regenerate the kettle-rusty README with the current StructuredMerge family and backend compatibility inventory.

- Discover sorted GitHub workflow paths in kettle-rusty Rust project facts.

- Discover Cargo package facts from a single explicit workspace member in kettle-rusty.

- Expose Cargo dependency requirements, sources, optionality, and target selectors in kettle-rusty facts.

- Discover workflow names, trigger keys, and job names alongside kettle-rusty workflow paths.

- Honor explicit kettle.yml template entries and disabled profiles in kettle-rusty packaged-template planning.

- Include source fragments in JSON owner analysis so host adapters can recover line provenance.

- Honor explicit local and profiled template roots in kettle-rusty, failing closed when a selected source is missing.

- Validate every Ruby host release artifact against its provenance digest, platform metadata, and cold-path evidence before publication.

- Expose the Rust ast-merge-git JSON merge3 operation through the generated Ruby host.

- Expose the opt-in ast-crispr profile-report bridge through the generated Ruby host.

- Expose the opt-in ast-template session-report bridge through the generated Ruby host.

- Expose explicit UTF-8 source-edit projection through the ast-crispr Ruby host bridge.

- Expose read-only ast-template directory plan reports through the generated Ruby host.

- Add a parser and source-preserving merge cold/warm benchmark for the compiled Ruby host.

- Expose opt-in Bash analysis and source-preserving merge operations through the generated Ruby host.

- Include stable top-level Bash variable assignments in the opt-in Rust owner projection.

- Extend the Bash Rust owner projection to literal-title test_expect_success calls.

- Refresh GitHub Actions references for the Rust test and Ruby host release workflows.

- Begin the structuredmerge-core typed facade with explicit operation roles and a shared TreeHaver source map that verifies exact bytes, SHA-256, encoding, line endings, ranges, and input limits without depending on the prototype facade.

- Add typed TreeHaver parser records, validated source-backed trees, and in-process provider selection with immutable registry snapshots and coarse batch dispatch; retain parser faults without hidden fallback.

- Add a typed native-Psych block-mapping path through TreeHaver into Rust-owned YAML entry analysis and source-preserving three-way merge, with an explicit native integration CI gate; generated host binding integration remains pending.

- Begin generated Ruby and Python structuredmerge-core bindings with typed parser-host batches, TreeHaver dispatch, and native Psych/LibCST callback tests; upstream generator fixes and full installed merge gates remain required before release.

- Expose the Rust-owned YAML mapping merge through the typed core facade and generated bindings, retaining shared conflict alternatives and native syntax rejection details; the complete portable result contract remains in progress.

- Add Rust-owned Python declaration merging from native LibCST facts through generated bindings, sharing TreeHaver parse and verification orchestration with YAML; installed-wheel tests cover exact source bytes, conflicts, syntax failures, and fail-closed unsupported syntax.

- Add an isolated core-only Ruby platform gem gate with explicit contents, ABI-scoped installation, linkage inspection, and real Psych/Rust merge tests in a fresh bundle; publication and source-gem gates remain open.

- Emit and independently verify exact source/output byte partitions from the shared owner renderer, including segment digests and source identities through Ruby and Python bindings; policy-specific preservation claims and dispositions remain in progress.

- Expose all validated native input parse results, diagnostics, and parser-selection provenance on typed merge results in both generated bindings.

- Retain native output-verification parse evidence through both bindings, including rejection diagnostics without exposing unverified merged output.

- Expose structured parser-service failure evidence for output verification, retaining provider identity and native fault details without returning unverified output.

- Generate Ruby RBS and Python native type declarations from the shared Alef configuration, ship them in isolated artifacts, and validate them in artifact tests.

- Expose scoped native merge profile descriptions and correlate merge results with the invoked profile, explicitly separating experimental support from parser availability and default approval.

- Generate Ruby and Python native-profile conformance tests from shared fixtures and run them against isolated installed core artifacts.

- Exercise native Python merges through generated fixture suites against the installed core wheel, using a test-only LibCST provider adapter.

- Run Alef-generated native YAML merge fixtures against the isolated installed core gem using the shared Psych test provider.

- Verify installed Ruby and Python parser callback retention, GC release, reentrant in-flight unregister, and re-registration lifecycle behavior.

- Verify overlapping installed-binding parser callbacks retain distinct batch results and old provider snapshots across unregister and re-registration.

- Expose optional monotonic operation deadlines through typed Ruby and Python parse/merge limits, rejecting late successful input and verification results.

- Expose shared one-way operation cancellation controls and controlled parse/native-merge calls through Alef-generated Ruby and Python bindings.

- Expose typed explicit UTF-8 source edits through generated Ruby and Python core bindings, validating source identity and bounded output while reusing the shared Rust renderer.

- Expose typed structural operation-profile batch reports through generated core bindings, sharing ast-crispr classification with the retained JSON report adapter.

- Expose typed match, selection, and destination profile reports through Ruby/Python core bindings, retaining ast-crispr defaults, unknown vocabulary, and optional comment-region values.

- Expose typed structural limit constraints and evaluation reports in generated Ruby/Python core APIs, retaining exactly-one defaults, empty conjunctions, and all six comparison operators.

- Expose the historical ast-crispr package boundary as a typed core report while retaining its fixture-compatible serialization and separating metadata from runtime capability claims.

- Typed template options, profile resolution, and read-only directory-plan reports in structuredmerge-core and generated Ruby/Python bindings; template application remains outside this API.

- Rust-owned exact-source structural diff primitive with deterministic owner changes, validated before/after byte regions, and independent order/layout evidence for the typed diff2 migration.

- TreeHaver-backed native structural diff orchestration with a YAML/Psych family entry point, validated before/after roles, retained parser and analysis failures, and cancellation-safe result handling.

- Typed YAML/Python native diff requests and results across generated Ruby/Python bindings, retaining request identity, exact source changes, parser evidence and fail-closed cancellation behavior without merged output.

- Add typed Rust operation-request normalization with role-keyed sources, operation policies, preserved extensions, verified local content resolution, and shared batch limits.

- Add request-correlated Rust operation-result checks for semantic roles, explicit selection, contradictory outcomes, source evidence, preservation claims, and batch identity.

- Add canonical diagnostic records to typed operation results, with causal/source validation, native-origin preservation, strict schema parsing, and explicit legacy-reason migration.

- Add canonical conflict records with verified source/output regions, ordered alternatives, independently supplied resolution authorization, and request-scoped batch evidence.

- Retain executed Rust owner-classification decisions and project edit/edit, delete/modify, and add/add conflicts into canonical source-verified records.

- Execute explicit native diff2 and merge3 profiles through the common Rust operation contract, retaining parser and decision evidence, verifying selected outputs, and rejecting unsupported requirements without fallback.

- Populate common native diff change spans from verified source bytes and digests, preserving UTF-8 byte coordinates and leaving absent revisions without fabricated ranges.

- Retain and validate native parser-node provenance for Rust-owned YAML mapping and Python declaration analysis, rejecting stale sources and missing, duplicate, misordered or out-of-owner node references.

- Share exact byte-gap layout evidence between native owner analysis and rendering, retaining source digests and explicit emission controllers without inferring comment attachment or deletion fallback.

- Execute bounded common analyze requests through TreeHaver and Rust family ownership, retaining native parse references, verified owner/layout evidence and explicit unsupported-policy failures without rendering output.

- Exercise common analyze, diff2 and merge3 execution with real LibCST syntax in the Python CI matrix, sharing the syntax projector with installed-wheel tests and preserving Rust-owned decisions.

- Add typed common-operation Rust facade entry points using registered ParserHost providers, checked inline source normalization and shared cancellation/deadline controls; unresolved source references never trigger implicit I/O.

- Expose the experimental common operation facade and DTOs through Alef; verify typed Python analyze, diff2, and merge3 with installed LibCST callbacks. Ruby typed policy input remains a documented generator gap.

- Add common typed analyze, diff2, and merge3 fixtures for installed Ruby/Psych and Python/LibCST bindings, including syntax rejection, conflicts, and byte preservation.

- Add Rust directional whole-owner classification with explicit incoming/current identities, current-preferred decisions, and exact layout evidence; merge2 facade execution remains unsupported.

- Add directional byte rendering for explicit Rust family insertion plans, preserving all current bytes and incoming/current provenance with independent byte and output-owner verification; native merge2 integration remains pending.

- Add internal TreeHaver-backed directional merge orchestration with Rust-owned planning, native output verification, explicit incoming/current identities, and cancellation checks; production merge2 facade support remains pending.

- Add Rust-owned Python directional placement using native whitespace-inclusive LibCST spans, preserving current comments and layout while inserting incoming-only declarations; common merge2 facade integration remains pending.

- Enable common typed merge2 execution for the explicit native Python declaration profile with Rust-owned current-preferred insertion, verified incoming/current provenance, stage-specific failure diagnostics, and installed-binding fixtures.

- Add explicit Ruby/Python typed API source-review snapshots with a non-mutating CI drift gate and packaged-surface checks; runtime semantic compatibility and platform ABI approval remain separate.

- Add an explicitly registered typed Rust TreeHaver language-pack provider with native node/error/comment facts, source validation and bounded projection; generated-core exports and Ruby consumer migration remain pending.

- Expose opt-in Rust language-pack parser registration and provider-neutral removal through both generated structuredmerge-core bindings, with shared TreeHaver lifecycle and installed-artifact parser tests.

- Preserve native tree-sitter extra-node flags in an opt-in versioned extension for typed Ruby TreeHaver consumer migration.

- Allow the existing nested JSON/JSONC/JSON5 merge engine to consume typed TreeHaver facts and caller-supplied output verification, including no-op results; retain native comment indexing without optional enrichment.

- Execute explicit nested JSON/JSONC/JSON5 merge2 and merge3 requests through the typed common facade with shared TreeHaver selection, canonical conflict records, mandatory output verification and replay-checked render evidence.

- Add Rust-owned JSON owner facts with parser-derived byte spans and a bounded exact-source owner comparison helper; reject ambiguous duplicate keys without claiming complete document diff coverage.

- Retain parser-node provenance through shared comment grouping and expose JSON comment coverage plus byte-exact blank-run layout evidence without changing legacy attachment behavior.

- Execute exact-source JSON diff2 through the typed common facade with nested native-span changes, whole-document trivia coverage, and independently recomputed evidence validation.

- Execute common typed JSON analysis with native owner/comment references, exact blank-gap bytes and controllers, explicit unresolved comment retention, and recomputed evidence validation.

- Generate and run shared JSON/JSONC/JSON5 operation fixtures through isolated installed Ruby and Python core bindings.

- Add Rust typed Git merge3 rendering over validated TreeHaver inputs, retaining verified clean edits and replayable conflict-marker provenance with explicit review-artifact limitations.

- Expose an explicit typed Git JSON merge3 profile through the common operation facade, validating marker options and replaying canonical conflict classifications and rendering evidence without prototype transport.

- Execute the existing Bash owner merge over validated TreeHaver facts with explicit output verification, including no-op selections; share native-node adaptation with typed JSON without parser rediscovery.

- Expose explicit common Bash owner analysis, exact-source diff2 and merge3 operations with native owner references, retained layout evidence and complete-byte diff summaries; unsupported policies fail closed.

- Implement typed directional Bash merge2 with current-preferred ownership, native-comment-aware insertion ranges, exact current-byte retention and fresh output verification; reject ambiguous placement instead of fabricating a three-way base.

- Add validated TreeHaver-based Go owner analysis and three-way merge execution, preserving native node references, the existing membership/edit safety guard, exact-source evidence, and fresh output verification.

- Execute typed Go analysis, structural diffs and three-way merges through kernel.go.owners.v1; retain the Go ownership guard as a validated whole-document canonical conflict instead of bypassing it through generic merge orchestration.

- Add current-preferred typed Go directional function insertion with native comment ranges, exact current-source retention and fresh output verification; reject mismatched package/import declarations for additions instead of silently dropping dependencies.

- Add typed Rust declaration analysis and guarded three-way merge over validated TreeHaver facts, sharing fresh output verification with typed Go execution while preserving each family ownership policy.

- Expose typed Rust declaration analysis, exact-source diff2 and guarded source-preserving merge3 through the common kernel API, with source-bound canonical membership conflicts and verified output reparsing.

- Add current-preferred typed Rust merge2 with native declaration/comment ranges, module documentation preservation, exact use-declaration compatibility, and verified source retention.

- Exercise all four typed Rust operations through shared Alef-generated Ruby/Python fixtures and isolated installed core-package tests.

- Add typed TypeScript/TSX declaration analysis and source-preserving merge3 over validated TreeHaver facts, retaining native wrapper spans and fresh output verification without host merge logic.

- Expose typed TypeScript/TSX analysis, diff2 and verified merge3 through the common kernel API with explicit grammar selection and dialect-bound analysis validation.

- Add typed TypeScript/TSX directional merge2 with current-byte retention, native declaration wrappers and comment ranges, preserved document headers, exact import compatibility and fresh output verification.

- Exercise typed TypeScript and TSX operations, including grammar-specific JSX behavior, through shared Alef-generated tests in isolated installed Ruby/Python core packages.

- Allow CI to export an allowlisted typed Ruby core platform gem and digest report without running the full installed-artifact harness, preserving ABI/API/linkage checks and explicit unrun-test states.

- Verify downloaded typed Ruby core exports before installation, rejecting digest, package, file allowlist, platform, Ruby ABI, and producer-report mismatches without claiming runtime validation.

- Document and verify typed parser snapshot retention during in-flight removal, same-ID re-registration, cancellation, and retired-host release without recreating a prototype registry API.

- Expose a typed, non-loading parser registry inventory in Rust with cached provider declarations, snapshot generation and descriptor digest, without conflating registration with availability or default authority.

- Expose the typed, non-loading parser registry inventory through generated Ruby and Python bindings, with installed-consumer tests for ownership, cached declarations, removal visibility, and no provider probes.

- Expose source-free parser selection reports through Rust and generated Ruby/Python APIs, sharing dispatch eligibility/probing and preserving unavailable, unprobed, rejection, and cancellation states without parsing or granting merge authority.

- Add generation-checked atomic parser replacement to TreeHaver, preserving in-flight snapshots and releasing retired providers outside registry locks.

- Expose generation-checked atomic ParserHost replacement through Rust and generated Ruby/Python bindings, preserving in-flight snapshots and rejecting stale or unknown registrations.

- Expose a typed, source-free operation profile catalog across Rust, Ruby and Python with declared operation sets, dialects and syntax limits; availability remains unprobed and default authority remains false.

- Dispatch smorg NAME to smorg-NAME on PATH with OS-native arguments and no implicit Unix shell fallback; add explicit benchmark-provider-merge3 while retaining positional benchmark compatibility in smorg-rs.

- Add an installed-executable real Git merge gate over every canonical JSON driver case; it exposes the unresolved delete/edit review-rendering gap without skipping that fixture.

- Run the installed smorg and smorg-rs real-Git gate in Linux CI with pinned canonical fixtures and retained failure evidence, separate from publication and default approval.

- Add an installed Python typed-core JSON adapter for the retained Slice 1023 benchmark, with cold-file and persistent-session protocols and explicit unsupported family coverage.

- Extend the installed typed-core benchmark adapter to Bash, Go, Rust and TypeScript/TSX owner-profile merge3 without old CLI fallback; retain explicit unsupported operation coverage.

- Exercise LibCST-backed Python merge2 and merge3 through the installed typed-core benchmark adapter, reusing the conformance parser projection without legacy host artifacts.

- Add an isolated installed Ruby/Psych typed benchmark adapter with explicit YAML merge3 scope, startup isolation, and transport regression checks.

- Prepare an allowlisted typed Ruby source archive through Alef in an isolated committed snapshot, recording provenance without claiming installation or publication readiness.

- Verify installed Python typed-core function parameter signatures and defaults against generated declarations through both native and public facade exports.

- Generate Python package documentation and Ruby/Python typed-core consumer test applications.

- Exercise generated Ruby and Python test applications with staged native-provider support in isolated pre-publication artifact gates; report registry installation separately.

- Add a typed Rust capability manifest that separates profile scope, snapshot-bound parser eligibility observations, and explicit default authority without parsing or merging source.

- Expose typed capability manifests in generated Ruby/Python bindings with installed-runtime tests for declarations, eligibility, probe faults, limits, cancellation and snapshot retention during host retirement.

- Run shared capability manifest and inventory fixtures through Alef-generated Ruby/Python e2e and test-app suites.

- Add the ast-merge merge-provider registry foundation with explicit workflow/backend declarations, bounded metadata, stable snapshot digests, and generation-checked replacement and retirement; registration alone grants no selection or default authority.

- Add snapshot-bound merge-provider declaration filtering and deterministic ranking through TreeHaver parser negotiation; provider constraints apply conjunctively to both parser observations and dispatch without changing existing explicit kernel profiles.

- Add a Rust typed WorkflowHost batch boundary over the merge registry, with TreeHaver-prepared source facts, explicit host execution ownership, bounded envelopes, cancellation and common-result validation; generated binding exposure and release gates remain pending.

- Expose typed WorkflowHost registration, inventory, prepared native-parser batches and bounded host-owned execution to Ruby and Python, with shared cancellation controls and no default-authority promotion.

- Extend installed Ruby/Python WorkflowHost lifecycle gates with GC retention/release, reentrant registry changes, stale generations, overlapping host threads and caller context, late-result cancellation, and bounded registered/retired/drained runtime-exit checks.

- Allow isolated Python core artifact gates to run all boundary and generated suites against an independently installed LibCST provider wheel, with separate provenance from the retained conformance adapter.

- Expose human and JSON version identity for smorg and smorg-rs using the linked typed kernel, with strict version arguments and no parser or grammar loading.

- Add an explicit cached-only TreeHaver language-pack provider mode that refuses implicit grammar acquisition, with isolated cold/corrupt-cache and pinned warm-grammar tests.

- Expose explicit cached-only language-pack parser registration in the typed Rust facade and generated Ruby/Python bindings, preserving legacy registration and shared registry lifetime semantics.

- Add an explicit typed merge-driver lane with cached-only parser selection, kernel-owned merge results, bounded inputs, and staged conflict/output policies; retain legacy entry points during migration.

- Add bounded real-Git verification for explicit typed CLI merges, including conflict policies, cold grammars, parser failures, quoted paths, index preservation, and guaranteed disposable-repository cleanup.

- Route explicit diff-driver selections through typed kernel diff2 with cached-only grammars, bounded sources, JSON/file reports, kernel-derived change exits, and real-Git external-diff verification.

- Add bounded, read-only CLI artifact-manifest integrity checks as an availability prerequisite, keeping signatures, build provenance, provider validity, and runtime availability explicitly unverified.

- Embed Cargo build target/profile/features and explicitly declared source identity in CLI version JSON without runtime checkout discovery or provenance/availability claims.

- Add bounded, opt-in local CLI candidate manifest assembly from embedded identity, measured executable bytes, and explicit declarations; preserve unsigned and unverified status.

- Expose the linked typed-kernel compiled provider inventory in CLI version JSON; preserve exact workflow/parser descriptors in candidate assembly and reject declaration drift without implying runtime availability.

- Implement read-only conflicts diff JSON through ast-merge-git with exact source digests and ours/base/theirs byte ranges; reject malformed markers and bound input/region sizes.

- Unify compiled kernel and host workflow executors in the merge registry, protect compiled IDs from host mutation, and execute explicit compiled batches with kernel ownership and bounded typed results.

- Expose bounded source-free workflow/parser selection reports and a controlled variant across the Rust, Ruby and Python facades, sharing execution query validation and immutable snapshot traces without claiming preflight authority.

- Add opt-in detached SSH authentication for CLI candidate manifests with explicit digest-pinned trust inputs, bounded verification, and no implied runtime or publication authority.

- Add strict declared-asset byte verification and per-provider asset evidence to CLI manifest integrity and signature checks without inferring linkage or runtime availability.

- Wire both typed CLI real-Git gates and prepared-grammar authentication into Linux CI using published fixtures and the exact locally prepared TSLP library, without typed-operation acquisition.

- Add explicit provider/parser registry generation and digest expectations for guarded workflow execution in Rust and generated Ruby/Python APIs, rejecting stale state before probes or callbacks without claiming full preflight authority.

- Add a bounded Python source-to-installed-wheel gate with Cargo-owned lock pruning, Maturin repackaging, dependency-pin checks, and guaranteed temporary build cleanup.

- Verify an independently installed psych-merge ParserHost through the full Ruby binding, generated e2e and test-app artifact gates, keeping the conformance projector as a separately reported mode.

- Expose retained-owner leading segment line selection with shared Ruby/Rust fixture coverage.

- Expose root preamble and postlude line selection with shared Ruby/Rust fixture coverage.

- Classify every physical source line by structural, comment, gap, root, or unmanaged ownership.

- Build byte-preserving render plans from ordered source-line ownership selections.

- Compose Rust comment and layout augmentation into explicit per-line source ownership.

- Compose Bash parser ownership, comments, layout gaps, and ordered source-line selections through the shared ast-merge renderer; retain the existing verified output until provider membership-change selections are supported.

- Convert removed-owner preservation lines into ordered semantic source selections for exact-byte rendering.

- [kc] ast-merge-rehome-source-fragments: Add shared Ruby and Rust inline-comment promotion contract, Ruby-compatible LF emission, and Bash native eligibility facts.

### Fixed

- Preserve Go package clauses in source-preserving two-way merges.

- Expand Rust source-preserving merge3 ownership beyond functions to named top-level items.

- Preserve Rust declaration kinds in source-aware host analysis and diff owner paths.

- Support conservative one-sided top-level owner additions and deletions during source-preserving three-way merges while retaining fail-closed layout checks.

- Build the TreeHaver consumer gem from its package directory in CI release and isolated-install workflows.

- Preserve TypeScript destination bytes in Rust two-way merges when no owners or imports are added.

- Report ambiguous managed-block markers without overwriting destination content in kettle-rusty.

- Apply package-scoped kettle-rusty recipes inside the selected single-member workspace package.

- Target README style planning and application at the selected workspace member.

- Resolve workspace-member SECURITY.md from the selected package when rendering README style.

- Preserve differing existing packaged templates and report ownership ambiguity in kettle-rusty.

- Retain malformed GitHub workflow paths in kettle-rusty facts with non-fatal parse diagnostics.

- Keep the Ruby host transport benchmark identity provider compatible with the workflow-host callback contract.

- Reject unsafe or glob-like Cargo workspace member paths in kettle-rusty discovery.

- Include the complete combined license text in Python wheels and validate wheel contents plus real LibCST/Rust merges in a fresh installed consumer environment.

- Give typed parser and native-merge service failures stable distinct core error codes, including consistent resource-limit classification and preserved provider fault text.

- Retain all validated input source descriptors on typed native syntax rejection and select syntax failures by semantic role before family analysis, independent of request order.

- Reject duplicate source IDs across typed parser batches before probes or parsing, including distinct requests with identical bytes or different merge roles.

- Retain independently validated merge input source descriptors on parser selection and callback failures while withholding incomplete parse results and output.

- Check cancellation and deadlines before classifying native parser callback faults or contained panics, consistently with parser probing.

- Include top-level error diagnostics for native syntax rejection, unsupported analysis, and input parser service failures while retaining detailed typed origin evidence.

- Export Python source descriptors and line-ending DTOs with their native identity so public SourceInput construction works without private-module types.

- Reject native merge family analysis that changes verified source bytes or supplies invalid owner ranges before classification.

- Validate embedded native analysis results against request sources and reconstructed Rust family decisions, rejecting inconsistent parser, owner, layout and attachment evidence while preserving compatible fields.

- Regenerate Ruby and Python bindings with Rust enum-key hashing and without invented defaults for required DTOs.

- Accept typed Ruby common-operation policy variants and exercise analyze, diff2, merge3, cancellation and wrong-payload rejection through installed Psych callbacks.

- Return native Ruby canonical/migration conflict and diagnostic record objects with explicit typed factories and readers; add installed Ruby/Python record-boundary regression coverage.

- Preserve typed Ruby OperationPolicy values on request getters using native from_* factories; replace experimental Data variants, verify all four policy payload round trips, and remove invented Python wire discriminators.

- Render absent conflict alternatives as empty review sides, append explicitly placed review blocks for deleted ours owners, preserve source bytes, and count marker positions by actual newlines; enable the canonical delete/edit Git case.

- Regenerate the typed Ruby core dispatcher with bounded interrupt-aware waits so an idle registered parser does not hang Ruby 3.2 interpreter shutdown.

- Build the retained historical Ruby regression extension explicitly before checkout tests; keep this test-only step separate from typed-core artifact production and publication.

- Reject successful typed JSON merge results with forged input parse evidence, unrelated output request IDs, or contradictory output parser-selection records.

- Reject typed JSON diff and merge evidence that mixes registry snapshot generations or digests across input parsing and output verification.

- Emit the retained benchmark diagnostic prefix for typed-core parser rejections, allowing expected malformed-input failures to satisfy the existing negative-input contract without changing the corpus or gate.

- Validate successful common native merge parse evidence against input/output bytes, selected candidates and one registry snapshot, rejecting forged or missing output parse records.

- Validate successful native merge source partitions against input and output bytes, require preservation claims, and reject inconsistent retained-source projections.

- Derive the typed Rust release dependency closure from Cargo metadata, validate it in CI and before release commands, and provide a side-effect-free release inventory listing.

- Reject missing merge-driver option values and unknown required promotion statuses before output writes, preserving current files on malformed CLI and attribute policies.

- Reject merge-driver report destinations that alias inputs or output, including hard links, symlinks, and new output paths, before any source or output writes.

- Clean disposable Python core artifact environments on success, failure, and handled interruption; retain reports, refuse low-disk runs, and disable pip download caching.

- Clean Ruby typed-core artifact installations and source-package snapshots on completion or failure while preserving reports and explicit exports.

- Stage merge-driver output and reports before replacement so report failures and partial staging writes preserve current bytes; report output-commit uncertainty explicitly.

- Correct generated Python LineEndings and ParseOptions constructor declarations: omission uses Rust defaults, while explicit None is rejected. Audit installed constructor and method signatures through native and public exports.

- Describe Ruby unit-enum values with RBS symbol aliases instead of nonexistent classes, and verify declared classes, readers, methods, and source-role values against isolated installed core artifacts.

- Declare frozen API review snapshots and retained legacy regression sources outside active Alef generation ownership, preserving independent API drift checks.

- Correct generated Python struct constructor enum annotations and verify explicit enum inputs, optional None, and rejection of implicit string/int coercion in installed artifacts.

- Generated Python capability assertions compare profile identifiers and parser-language strings exactly rather than case-folding indexed fields.

- Common-operation diagnostics classify source and parser-result resource limits consistently as resource_limit, while preserving opaque provider-native error codes and failure evidence.

- Keep test-only Psych native byte-span projection consistent across BOM column conventions in Psych 5.3.1 and 5.5.0 without preprocessing source bytes.

- Reject ambiguous merge source forms, duplicate options and excess positional arguments before writes; validate diff path options and support read-only per-command help and option terminators.

- Write canonical typed CLI error reports for selection/source rejection and kernel failures without fabricating operation results; preserve no-write behavior for malformed invocations and unsafe report paths.

- Bound real-Git gate subprocess capture, file writes, deadlines, and live disk reserve; disable child core dumps and clean legacy disposable repositories while retaining compact CI evidence.

- Make CLI Git installation scope-aware and ownership-safe, preserve user configuration, and report partial failures without claiming complete driver setup.

- Normalize Git external-diff absent sides without opening devices and compare validated zero-byte JSON documents through kernel owner semantics, with real-Git added/deleted regression coverage.

- Pin negotiated compiled-workflow parsers before dispatch and output verification, fail without alternate probing when availability changes, and preserve policy-selection provenance and semantic/parser dialect separation.

- Require complete compiled parser/workflow declarations for non-development CLI manifest assembly, and expose strict shared inventory checks in integrity and signature verification.

- Run cross-language tooling audits in the installed CLI CI job with pinned shared fixtures, explicit Ruby setup, real manifest tests for both executables, retained logs, and disposable build cleanup.

- Align all kernel CI fixture checkouts with the reviewed published revision containing current CLI conformance cases.

- Regenerate the Python cancellation-control wrapper with an implementation-scoped Clippy allowance, preserving explicit construction and the reviewed API.

[Unreleased]: https://github.com/structuredmerge/structuredmerge/compare/v0.2.1...HEAD
[0.2.1]: https://github.com/structuredmerge/structuredmerge/compare/b7b632b03cf86b76355080ce13bd99cd5aa4fc6d...v0.2.1
[0.2.1t]: https://github.com/structuredmerge/structuredmerge/releases/tag/v0.2.1

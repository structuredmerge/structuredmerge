//! The YAML profile over the tree-sitter tree.

use ast_merge::ThreeWayMergeOutcome;
use ast_merge::merge_profile::{build_merge_tree, merge_text, merge_text_two_way};
use ast_merge::recursive_merge::MergeNode;
use tree_haver::ParserRequest;
use yaml_merge::profile::YAML_PROFILE;

fn tree(source: &str) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: "yaml".to_string(),
        dialect: None,
    });
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &YAML_PROFILE)
}

#[test]
fn the_walk_merges_yaml_through_the_tree_sitter_tree() {
    for (texts, expected) in [
        (["a: one\n", "a: one\nb: two\n", "a: three\n"], "a: three\nb: two\n"),
        // Nested mappings are descended into, to any depth.
        (
            [
                "a:\n  b: 1\n  c: 2\nd: 4\n",
                "a:\n  b: 10\n  c: 2\nd: 4\n",
                "a:\n  b: 1\n  c: 20\n  e: 5\nd: 4\nf: 6\n",
            ],
            "a:\n  b: 10\n  c: 20\n  e: 5\nd: 4\nf: 6\n",
        ),
        // Comments travel with the entry below them or stay on its line.
        (
            [
                "# head\na: 1 # one\nb: 2\n",
                "# head\na: 1 # one\nb: 3\n",
                "# head\n\n# new\nz: 0\na: 1 # one\nb: 2\n",
            ],
            "# head\n\n# new\nz: 0\na: 1 # one\nb: 3\n",
        ),
        // A flow mapping on one line is text, merged by word.
        (["a: {x: 1, y: 2}\n", "a: {x: 3, y: 2}\n", "a: {x: 1, y: 4}\n"], "a: {x: 3, y: 4}\n"),
        // A sequence is text, merged by line.
        (
            ["l:\n  - a\n  - b\n", "l:\n  - a\n  - b\n  - c\n", "l:\n  - z\n  - a\n  - b\n"],
            "l:\n  - z\n  - a\n  - b\n  - c\n",
        ),
        (["---\na: 1\n", "---\na: 2\n", "---\na: 1\nb: 2\n"], "---\na: 2\nb: 2\n"),
        // A key written twice pairs by occurrence.
        (["a: one\n", "a: one\na: two\n", "a: three\n"], "a: three\na: two\n"),
    ] {
        let merged = merge_text(&tree, texts[0], texts[1], texts[2]);
        assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{:?}", merged.conflicts);
        assert_eq!(merged.output.as_deref(), Some(expected));
    }
    let conflict =
        merge_text(&tree, "a:\n  b: 1\nc: 1\n", "a:\n  b: 2\nc: 1\n", "a:\n  b: 3\nc: 2\n");
    assert_eq!(conflict.outcome, ThreeWayMergeOutcome::Conflict);
    assert_eq!(conflict.conflicts[0].path, "/key:a/key:b");
}

#[test]
fn the_walk_adds_what_a_yaml_template_brings() {
    // The destination's values and comments stand; the template's entries
    // it lacks are added, inside the mapping they belong to.
    assert_eq!(
        merge_text_two_way(&tree, "a: 1\nb: 2\n", "b: 3\nc: 4\n").as_deref(),
        Ok("a: 1\nb: 3\nc: 4\n")
    );
    assert_eq!(
        merge_text_two_way(&tree, "# t\na:\n  x: 1\n  y: 2\n", "# d\na:\n  y: 5\n  z: 6\nq: 1\n")
            .as_deref(),
        Ok("# d\na:\n  x: 1\n  y: 5\n  z: 6\nq: 1\n")
    );
}

#[test]
fn yaml_template_populates_empty_destination_and_aligns_mismatched_indentation() {
    assert_eq!(merge_text_two_way(&tree, "a: 1\n", "").as_deref(), Ok("a: 1\n"));
    assert_eq!(
        merge_text_two_way(&tree, "a:\n  l:\n    - x\n", "a:\n    k: 1\n").as_deref(),
        Ok("a:\n    l:\n      - x\n    k: 1\n")
    );
}

#[test]
fn yaml_three_way_merges_cleanly_when_ours_lacks_final_newline() {
    let merged =
        merge_text(&tree, "stable: true\n", "stable: true\nours: 1", "stable: true\ntheirs: 2\n");
    assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{:?}", merged.conflicts);
    assert_eq!(merged.output.as_deref(), Some("stable: true\nours: 1\ntheirs: 2\n"));
}

#[test]
fn yaml_template_adds_missing_items_where_the_destination_has_none() {
    for (template, destination, expected) in [
        ("l: [x, z]\n", "l: [x]\n", "l: [x, z]\n"),
        // The destination's own item stands, with the comment above it.
        ("l:\n  - x\n  - z\n", "l:\n  - x\n  - y\n", "l:\n  - x\n  - y\n"),
        ("l:\n  - x\n  - z\n", "l:\n  - x\n  # y\n  - y\n", "l:\n  - x\n  # y\n  - y\n"),
        // A comment is not an item.
        ("l:\n  - x\n  - z\n", "l:\n  - x\n  # end\n", "l:\n  - x\n  - z\n  # end\n"),
        // The same items, quoted and in another order.
        ("l: [\"x\", z]\n", "l: [z, 'x']\n", "l: [z, 'x']\n"),
        ("m:\n  - r: 1\n  - r: 2\n", "m:\n  - r: 2\n  - r: 1\n", "m:\n  - r: 2\n  - r: 1\n"),
        // An item that is a mapping without a name, with a comment above it.
        (
            "m:\n  # one\n  - r: 1\n    s: 1\n  - r: 2\n",
            "m:\n  # mine\n  - r: 3\n",
            "m:\n  # mine\n  - r: 3\n",
        ),
        // So does an item with a name.
        (
            "s:\n  - name: Lint\n    run: l\n",
            "s:\n  - name: Mine\n    run: m\n",
            "s:\n  - name: Mine\n    run: m\n",
        ),
        (
            "s:\n  - name: Test\n  - name: Lint\n",
            "s:\n  - name: Mine\n  - name: Test\n",
            "s:\n  - name: Mine\n  - name: Test\n  - name: Lint\n",
        ),
        // The line that opens a list is not an item, with or without a
        // comment above it.
        ("# c\np:\n  - k\nd: 1\nf: 1\n", "f: 1\np:\n  - k\n", "f: 1\n# c\np:\n  - k\nd: 1\n"),
    ] {
        assert_eq!(merge_text_two_way(&tree, template, destination).as_deref(), Ok(expected));
    }
}

#[test]
fn yaml_block_sequence_of_mappings_does_not_bleed_lines_across_items() {
    let template = "\
updates:
  - package-ecosystem: github-actions
    directory: /
    schedule:
      interval: weekly
";
    let destination = "\
updates:
  - package-ecosystem: bundler
    directory: /
    schedule:
      interval: daily
";
    // The destination's own entry stands.
    assert_eq!(merge_text_two_way(&tree, template, destination).as_deref(), Ok(destination));

    // Below an entry both hold, the template's is added whole.
    let destination = "\
updates:
  - package-ecosystem: bundler
    directory: /
    schedule:
      interval: daily
";
    let template = destination.replace("daily", "monthly")
        + template.strip_prefix("updates:\n").expect("the list's first line");
    let expected = destination.to_owned()
        + template.split_once("monthly\n").expect("the first entry's last line").1;
    assert_eq!(merge_text_two_way(&tree, &template, destination).as_deref(), Ok(&*expected));
}

fn steps(items: &str) -> String {
    format!("jobs:\n  t:\n    steps:\n{items}")
}

#[test]
fn a_yaml_item_that_changed_is_not_added_beside_itself() {
    // Known by name, or by the action without its version; the template's
    // entries are added inside the item.
    let template = steps(
        "      - uses: actions/checkout@v5\n        with:\n          fetch-depth: 0\n      - name: Test\n        run: rake\n        shell: bash\n",
    );
    let destination =
        steps("      - uses: actions/checkout@v4\n      - name: Test\n        run: rake spec\n");
    assert_eq!(
        merge_text_two_way(&tree, &template, &destination).unwrap(),
        steps(
            "      - uses: actions/checkout@v4\n        with:\n          fetch-depth: 0\n      - name: Test\n        run: rake spec\n        shell: bash\n"
        )
    );

    for (template, destination, expected) in [
        // The one step that uses an action is that step under any name.
        (
            "s:\n  - name: Checkout\n    uses: actions/checkout@v5\n",
            "s:\n  - uses: actions/checkout@v4\n",
            "s:\n  - uses: actions/checkout@v4\n    name: Checkout\n",
        ),
        // An action used twice does not tell the two steps apart.
        (
            "s:\n  - name: a\n    uses: up@v5\n  - name: b\n    uses: up@v5\n",
            "s:\n  - name: a\n    uses: up@v4\n",
            "s:\n  - name: a\n    uses: up@v4\n  - name: b\n    uses: up@v5\n",
        ),
        (
            "u:\n  - package-ecosystem: npm\n    directory: /\n    open: 1\n  - package-ecosystem: npm\n    directory: /web\n",
            "u:\n  - package-ecosystem: \"npm\"\n    directory: \"/\"\n",
            "u:\n  - package-ecosystem: \"npm\"\n    directory: \"/\"\n    open: 1\n  - package-ecosystem: npm\n    directory: /web\n",
        ),
        // Nothing identifies the item: the destination's stands.
        (
            "m:\n  - ruby: '3.4'\n    exp: false\n    new: 1\n",
            "m:\n  - ruby: '3.4'\n    exp: true\n",
            "m:\n  - ruby: '3.4'\n    exp: true\n",
        ),
        // Items that open with different entries.
        (
            "s:\n  - id: x\n    name: n\n    run: a\n",
            "s:\n  - name: n\n    id: x\n    run: b\n",
            "s:\n  - name: n\n    id: x\n    run: b\n",
        ),
        // The item's own indentation holds for what is added to it.
        (
            "s:\n    - name: x\n      env:\n        Q: 1\n",
            "s:\n- name: x\n  run: b\n",
            "s:\n- name: x\n  env:\n    Q: 1\n  run: b\n",
        ),
        ("b:\n  - 'main'\n  - dev\n", "b:\n  - main\n", "b:\n  - main\n  - dev\n"),
    ] {
        assert_eq!(merge_text_two_way(&tree, template, destination).as_deref(), Ok(expected));
    }
}

#[test]
fn yaml_items_edited_on_both_sides_merge_entry_by_entry() {
    let base = "s:\n  - name: Setup\n    uses: ruby/setup@v1\n    with:\n      bundler: latest\n      cache: true\n";
    let bumped = base.replace("@v1", "@v2");
    let uncached = base.replace("cache: true", "cache: false");
    let merged = merge_text(&tree, base, &bumped, &uncached);
    assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{:?}", merged.conflicts);
    assert_eq!(merged.output, Some(bumped.replace("cache: true", "cache: false")));

    // A new first entry does not hide the edits below it.
    let opened = base.replace("- name: Setup", "- id: s\n    name: Setup");
    let merged = merge_text(&tree, base, &opened, &uncached);
    assert_eq!(merged.output, Some(opened.replace("cache: true", "cache: false")));

    // Without an identity the item is merged by line.
    let base = "s:\n  - run: a\n    x: 1\n    y: 1\n";
    let merged =
        merge_text(&tree, base, &base.replace("run: a", "run: b"), &base.replace("y: 1", "y: 2"));
    assert_eq!(merged.output.as_deref(), Some("s:\n  - run: b\n    x: 1\n    y: 2\n"));

    let merged = merge_text(
        &tree,
        base,
        &base.replace("run: a", "run: b"),
        &base.replace("run: a", "run: c"),
    );
    assert_eq!(merged.outcome, ThreeWayMergeOutcome::Conflict);
}

#[test]
fn a_renamed_yaml_step_is_merged_with_the_one_that_runs_its_action() {
    for (template, destination, expected) in [
        (
            "s:\n  - name: Checkout\n    uses: co@v5\n    with:\n      depth: 0\n",
            "s:\n  - name: Get code\n    uses: co@v4\n    env:\n      Q: 1\n",
            "s:\n  - name: Get code\n    uses: co@v4\n    with:\n      depth: 0\n    env:\n      Q: 1\n",
        ),
        // The two open with different entries, and are indented differently.
        (
            "s:\n  - name: Checkout\n    uses: co@v5\n    with:\n      depth: 0\n",
            "s:\n    -   uses: co@v4\n        env:\n          Q: 1\n",
            "s:\n    -   uses: co@v4\n        name: Checkout\n        with:\n          depth: 0\n        env:\n          Q: 1\n",
        ),
        (
            "s:\n  - with:\n      depth: 0\n    uses: co@v5\n",
            "s:\n  - uses: co@v4",
            "s:\n  - uses: co@v4\n    with:\n      depth: 0\n",
        ),
        (
            "s:\n  - with:\n      depth: 0\n      ref: x\n    uses: co@v5\n",
            "s:\n  - uses: co@v4\n    with:\n      depth: 1\n",
            "s:\n  - uses: co@v4\n    with:\n      depth: 1\n      ref: x\n",
        ),
    ] {
        assert_eq!(merge_text_two_way(&tree, template, destination).as_deref(), Ok(expected));
    }
    // A blank line or a comment above an item is above its dash.
    assert_eq!(
        merge_text_two_way(
            &tree,
            "s:\n  - run: a\n\n  - name: C\n    uses: co@v5\n    env: 1\n",
            "s:\n  - run: a\n\n  - uses: co@v4\n",
        )
        .as_deref(),
        Ok("s:\n  - run: a\n\n  - uses: co@v4\n    name: C\n    env: 1\n")
    );
    assert_eq!(
        merge_text_two_way(
            &tree,
            "s:\n  - run: a\n  # t\n  - name: C\n    uses: co@v5\n    env: 1\n",
            "s:\n  - run: a\n  # d\n  - uses: co@v4\n",
        )
        .as_deref(),
        Ok("s:\n  - run: a\n  # d\n  - uses: co@v4\n    name: C\n    env: 1\n")
    );

    // One side renames the step, the other changes what it runs.
    let base = "s:\n  - name: A\n    uses: co@v1\n    env: 1\n";
    let (renamed, bumped) = (base.replace("A", "B"), base.replace("@v1", "@v2"));
    let expected = Some(renamed.replace("@v1", "@v2"));
    for (ours, theirs) in [(&renamed, &bumped), (&bumped, &renamed)] {
        let merged = merge_text(&tree, base, ours, theirs);
        assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{:?}", merged.conflicts);
        assert_eq!(merged.output, expected);
    }
}

#[test]
fn a_negative_yaml_flow_item_is_not_its_positive() {
    assert_eq!(
        merge_text_two_way(&tree, "l: [1, -1]\n", "l: [1]\n").as_deref(),
        Ok("l: [1, -1]\n")
    );
    assert_eq!(
        merge_text_two_way(&tree, "l:\n  - 1\n  - -1\n", "l:\n  - 1\n").as_deref(),
        Ok("l:\n  - 1\n  - -1\n")
    );
}

#[test]
fn a_yaml_block_item_is_not_added_to_a_flow_sequence() {
    for (template, destination) in
        [("b:\n  - main\n  - dev\n", "b: [main]\n"), ("b: [main, dev]\n", "b:\n  - main\n")]
    {
        assert_eq!(merge_text_two_way(&tree, template, destination).as_deref(), Ok(destination));
    }
}

#[test]
fn yaml_items_that_say_different_things_are_different_items() {
    let update = |paths: &str| {
        format!("  - package-ecosystem: npm\n    directories: {paths}\n    open: 1\n")
    };
    let (web, api) = (update("[\"/web\"]"), update("[\"/api\"]"));
    assert_eq!(
        merge_text_two_way(&tree, &format!("u:\n{web}{api}"), &format!("u:\n{api}")).unwrap(),
        format!("u:\n{web}{api}")
    );
    // One list of directories in either style.
    let block = "u:\n  - package-ecosystem: npm\n    directories:\n      - /web\n    open: 2\n";
    assert_eq!(merge_text_two_way(&tree, &format!("u:\n{web}"), block).as_deref(), Ok(block));

    // Another step reads each `id`: neither stands for the other.
    let step = |id: &str| format!("  - id: {id}\n    uses: build@v1\n");
    let (a, b) = (step("a"), step("b"));
    assert_eq!(
        merge_text_two_way(&tree, &format!("s:\n{a}{b}"), &format!("s:\n{b}")).unwrap(),
        format!("s:\n{a}{b}")
    );
    // Two steps of one job that run one action are still told apart: the
    // destination's is neither of them, and stands.
    let named = "s:\n  - name: x\n    uses: build@v1\n";
    assert_eq!(merge_text_two_way(&tree, &format!("s:\n{a}{b}"), named).as_deref(), Ok(named));

    for (template, destination, expected) in [
        ("v: [true, \"true\"]\n", "v: [true]\n", "v: [true, \"true\"]\n"),
        ("v:\n  - 1.0\n  - '1.0'\n", "v:\n  - 1.0\n", "v:\n  - 1.0\n  - '1.0'\n"),
        ("v: ['1.0']\n", "v: [\"1.0\"]\n", "v: [\"1.0\"]\n"),
        ("v: ['main']\n", "v: [main]\n", "v: [main]\n"),
    ] {
        assert_eq!(merge_text_two_way(&tree, template, destination).as_deref(), Ok(expected));
    }
}

#[test]
fn yaml_identities_are_read_from_whole_scalars() {
    let update =
        |paths: &str| format!("  - package-ecosystem: npm\n    directories:{paths}\n    open: 1\n");
    for (one, other) in [
        (" [\"/web #one\"]", " [\"/web #two\"]"),
        ("\n      - /web,/api", "\n      - /web\n      - /api"),
    ] {
        let (one, other) = (update(one), update(other));
        assert_eq!(
            merge_text_two_way(&tree, &format!("u:\n{one}{other}"), &format!("u:\n{other}")),
            Ok(format!("u:\n{one}{other}"))
        );
    }
    // Style, order and comments say nothing about which directories they are.
    let block = format!("u:\n{}", update("\n      - /api # b\n      # a\n      - '/web'"));
    let flow = format!("u:\n{}", update(" [\"/web\", /api]"));
    assert_eq!(merge_text_two_way(&tree, &flow, &block).as_ref(), Ok(&block));

    // Quotes make a string of these.
    for plain in [".inf", "-.INF", ".nan", "0x1F", "0o17", "-1e3", "12"] {
        let both = format!("v: [{plain}, \"{plain}\"]\n");
        assert_eq!(merge_text_two_way(&tree, &both, &format!("v: [{plain}]\n")), Ok(both));
    }
    // These are strings already.
    for plain in ["0xproject1", "0o9", "0x", "inf", "nan", "1.2.3"] {
        let destination = format!("v: [{plain}]\n");
        let template = format!("v: [\"{plain}\"]\n");
        assert_eq!(merge_text_two_way(&tree, &template, &destination), Ok(destination));
    }
}

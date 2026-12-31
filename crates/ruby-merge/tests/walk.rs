//! The Ruby profile over both parsers' trees: every case holds for Prism
//! and for tree-sitter.

use std::sync::Arc;

use ast_merge::ThreeWayMergeOutcome;
use ast_merge::merge_profile::{build_merge_tree, merge_text, merge_text_two_way};
use ast_merge::recursive_merge::{
    MergeMode, MergeNode, MergeSources, identities_kept, merge_with_floor,
};
use ruby_merge::profile::RUBY_PROFILE;
use tree_haver::{
    ParserRequest,
    service::*,
    source::{SourceEncoding, SourceRole, source_input},
};

fn tree_sitter(source: &str) -> Result<MergeNode, String> {
    let parsed = tree_haver::parse_normalized_with_language_pack(&ParserRequest {
        source: source.to_string(),
        language: "ruby".to_string(),
        dialect: None,
    });
    if !parsed.ok {
        return Err(parsed.diagnostics.join("; "));
    }
    build_merge_tree(source, &parsed.nodes, &parsed.root_id, &RUBY_PROFILE)
}

fn prism(source: &str) -> Result<MergeNode, String> {
    let registry = ParserRegistry::default();
    registry.register(Arc::new(prism_merge::PrismProvider::new())).unwrap();
    let request = ParseRequest {
        schema: PARSE_REQUEST_SCHEMA.into(),
        request_id: "walk".into(),
        source: source_input(
            "walk".into(),
            SourceRole::Source,
            SourceEncoding::Utf8,
            source.as_bytes().to_vec(),
        )
        .unwrap(),
        language: "ruby".into(),
        dialect: None,
        selection: ParserSelection {
            backend_id: Some("prism".into()),
            preference: vec![],
            required_capabilities: vec![],
        },
        options: ParseOptions {
            comments: false,
            tokens: false,
            diagnostics: true,
            native_extensions: false,
        },
        metadata: Default::default(),
        extra: Default::default(),
    };
    let context = ExecutionContext {
        cancelled: Default::default(),
        deadline: None,
        max_batch_items: 1,
        max_input_bytes: u64::MAX,
        max_nodes: usize::MAX,
        max_diagnostics: usize::MAX,
    };
    let results = TreeHaverParseService::default()
        .parse_batch(vec![request], &registry.snapshot().unwrap(), &context)
        .map_err(|error| format!("{error:?}"))?;
    let nodes = results[0].normalized_nodes()?;
    build_merge_tree(source, &nodes, "prism:0", &RUBY_PROFILE)
}

type Parser = fn(&str) -> Result<MergeNode, String>;
const PARSERS: [(&str, Parser); 2] = [("prism", prism), ("tree-sitter", tree_sitter)];

#[test]
fn the_walk_merges_ruby_classes_methods_and_calls() {
    for (texts, expected) in [
        // Each side adds a method below the last one of a class.
        (
            [
                "class A\n  def a\n    1\n  end\nend\n",
                "class A\n  def a\n    1\n  end\n\n  def b\n    2\n  end\nend\n",
                "class A\n  def a\n    1\n  end\n\n  def c\n    3\n  end\nend\n",
            ],
            "class A\n  def a\n    1\n  end\n\n  def b\n    2\n  end\n\n  def c\n    3\n  end\nend\n",
        ),
        // A class in a module is descended into: one side changes a method,
        // the other adds one with its comment and changes a constant.
        (
            [
                "module M\n  V = 1\n\n  class A\n    def a\n      1\n    end\n  end\nend\n",
                "module M\n  V = 1\n\n  class A\n    def a\n      11\n    end\n  end\nend\n",
                "module M\n  V = 2\n\n  class A\n    def a\n      1\n    end\n\n    # b\n    def b = 2\n  end\nend\n",
            ],
            "module M\n  V = 2\n\n  class A\n    def a\n      11\n    end\n\n    # b\n    def b = 2\n  end\nend\n",
        ),
        // A singleton method and an instance method of one name are two.
        (
            [
                "class A\n  def a = 1\n  def self.a = 1\nend\n",
                "class A\n  def a = 2\n  def self.a = 1\nend\n",
                "class A\n  def a = 1\n  def self.a = 3\nend\n",
            ],
            "class A\n  def a = 2\n  def self.a = 3\nend\n",
        ),
        // A call is known by its method and first argument: one side
        // changes a gem's version, the other the gem below it.
        (
            [
                "# frozen_string_literal: true\n\nsource \"https://rubygems.org\"\n\ngem \"rake\", \"~> 12\"\ngem \"rspec\", \"~> 3.0\"\n",
                "# frozen_string_literal: true\n\nsource \"https://rubygems.org\"\n\ngem \"rake\", \"~> 13\"\ngem \"rspec\", \"~> 3.0\"\n",
                "# frozen_string_literal: true\n\nsource \"https://rubygems.org\"\n\ngem \"rake\", \"~> 12\"\ngem \"rspec\", \"~> 3.13\"\n",
            ],
            "# frozen_string_literal: true\n\nsource \"https://rubygems.org\"\n\ngem \"rake\", \"~> 13\"\ngem \"rspec\", \"~> 3.13\"\n",
        ),
        // A block is descended into, and a call that assigns is known by
        // its receiver.
        (
            [
                "Gem::Specification.new do |spec|\n  spec.name = \"a\"\n  spec.version = \"1\"\nend\n",
                "Gem::Specification.new do |spec|\n  spec.name = \"a\"\n  spec.version = \"2\"\nend\n",
                "Gem::Specification.new do |spec|\n  spec.name = \"b\"\n  spec.version = \"1\"\n  spec.license = \"MIT\"\nend\n",
            ],
            "Gem::Specification.new do |spec|\n  spec.name = \"b\"\n  spec.version = \"2\"\n  spec.license = \"MIT\"\nend\n",
        ),
        // One side removes a method with its comment; the other edits the
        // method after it.
        (
            [
                "class A\n  # old\n  def old\n    0\n  end\n\n  def keep\n    1\n  end\nend\n",
                "class A\n  def keep\n    1\n  end\nend\n",
                "class A\n  # old\n  def old\n    0\n  end\n\n  def keep\n    2\n  end\nend\n",
            ],
            "class A\n  def keep\n    2\n  end\nend\n",
        ),
    ] {
        for (parser, tree) in PARSERS {
            let merged = merge_text(&tree, texts[0], texts[1], texts[2]);
            assert_eq!(
                merged.outcome,
                ThreeWayMergeOutcome::Clean,
                "{parser} {texts:?} {:?} {:?}",
                merged.conflicts,
                merged.diagnostics
            );
            assert_eq!(
                merged.output.as_deref(),
                Some(expected),
                "{parser} {:?}",
                merged.diagnostics
            );
        }
    }
}

#[test]
fn a_ruby_conflict_is_the_method_both_sides_changed() {
    for (parser, tree) in PARSERS {
        let merged = merge_text(
            &tree,
            "class A\n  def a\n    1\n  end\n\n  def b\n    1\n  end\nend\n",
            "class A\n  def a\n    2\n  end\n\n  def b\n    1\n  end\n\n  def c = 1\nend\n",
            "class A\n  def a\n    3\n  end\n\n  def b\n    5\n  end\nend\n",
        );
        assert_eq!(merged.outcome, ThreeWayMergeOutcome::Conflict, "{parser}");
        assert_eq!(merged.conflicts.len(), 1, "{parser} {:?}", merged.conflicts);
        assert_eq!(merged.conflicts[0].path, "/class:A/def:a", "{parser}");
    }
}

#[test]
fn a_ruby_template_adds_what_the_destination_lacks() {
    for (parser, tree) in PARSERS {
        assert_eq!(
            merge_text_two_way(
                &tree,
                "class A\n  def a\n    1\n  end\n\n  def b\n    2\n  end\nend\n",
                "class A\n  def a\n    9\n  end\nend\n",
            )
            .as_deref(),
            Ok("class A\n  def a\n    9\n  end\n\n  def b\n    2\n  end\nend\n"),
            "{parser}"
        );
    }
}

#[test]
fn a_ruby_template_addition_brings_the_blank_line_below_it() {
    let method = "class A\n  def new\n    0\n  end\n\n  def a\n    1\n  end\nend\n";
    for (template, destination, expected) in [
        // The destination's first statement has a comment and no gap.
        ("gem \"a\"\n\ngem \"b\"\n", "# mine\ngem \"b\"\n", "gem \"a\"\n\n# mine\ngem \"b\"\n"),
        (
            method,
            "class A\n  # mine\n  def a\n    1\n  end\nend\n",
            "class A\n  def new\n    0\n  end\n\n  # mine\n  def a\n    1\n  end\nend\n",
        ),
        // What follows the addition is a statement only the destination has.
        (
            "def new\n  0\nend\n\ndef a\n  1\nend\n",
            "x = 1\n\ndef a\n  2\nend\n",
            "def new\n  0\nend\n\nx = 1\n\ndef a\n  2\nend\n",
        ),
    ] {
        for tree in [tree_sitter, prism] {
            assert_eq!(merge_text_two_way(&tree, template, destination).as_deref(), Ok(expected));
        }
    }
}

#[test]
fn changing_the_quotes_of_a_plain_call_argument_does_not_add_a_second_call() {
    let template = "gem 'rake', '~> 13'\ngem 'rspec'\n";
    let destination = "gem \"rake\", \"~> 12\"\n";
    for (parser, tree) in PARSERS {
        assert_eq!(
            merge_text_two_way(&tree, template, destination).as_deref(),
            Ok("gem \"rake\", \"~> 12\"\ngem 'rspec'\n"),
            "{parser}"
        );
    }
}

#[test]
fn a_literal_argument_and_an_interpolated_argument_are_distinct() {
    let template = "gem '#{name}'\n";
    let destination = "gem \"#{name}\"\n";
    for (parser, tree) in PARSERS {
        let output = merge_text_two_way(&tree, template, destination).unwrap();
        assert!(output.contains(template) && output.contains(destination), "{parser}: {output}");
    }
}

#[test]
fn both_sides_can_add_the_first_member_of_a_ruby_declaration() {
    for header in ["class A < B", "module M", "class << self"] {
        let base = format!("{header}\nend\n");
        let ours = format!("{header}\n  def a = 1\nend\n");
        let theirs = format!("{header}\n  def b = 2\nend\n");
        let expected = format!("{header}\n  def a = 1\n  def b = 2\nend\n");
        for (parser, tree) in PARSERS {
            let merged = merge_text(&tree, &base, &ours, &theirs);
            assert_eq!(
                merged.outcome,
                ThreeWayMergeOutcome::Clean,
                "{parser}, {header}: {:?}",
                merged.conflicts
            );
            assert_eq!(merged.output.as_deref(), Some(expected.as_str()), "{parser}, {header}");
        }
    }
}

#[test]
fn a_template_can_add_the_first_statement_of_a_block() {
    for (start, end) in [("group :test do", "end"), ("group(:test) { |context|", "}")] {
        let current = format!("{start}\n{end} # current\n");
        let template = format!("{start}\n  gem \"rspec\"\n{end}\n");
        let expected = format!("{start}\n  gem \"rspec\"\n{end} # current\n");
        for (parser, tree) in PARSERS {
            assert_eq!(
                merge_text_two_way(&tree, &template, &current).as_deref(),
                Ok(expected.as_str()),
                "{parser}, {start}",
            );
        }
    }
}

#[test]
fn the_walk_preserves_ruby_method_visibility() {
    let private = "class A\n  private\n\n  def secret = 1\nend\n";
    let public = "class A\n  def public_method = 2\nend\n";
    let combined = "class A\n  def public_method = 2\n  private\n\n  def secret = 1\nend\n";
    let other_secret = "class A\n  private\n\n  def other_secret = 3\nend\n";
    let both_private = "class A\n  private\n\n  def other_secret = 3\n\n  def secret = 1\nend\n";
    for (parser, tree) in PARSERS {
        for (template, destination, expected) in [
            (private, public, combined),
            (public, private, combined),
            (other_secret, private, both_private),
            ("class A\n  def secret = 2\nend\n", private, private),
        ] {
            assert_eq!(
                merge_text_two_way(&tree, template, destination).as_deref(),
                Ok(expected),
                "{parser}, {template:?}"
            );
        }
        let merged = merge_text(&tree, "class A\nend\n", public, private);
        assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{parser}: {merged:?}");
        assert_eq!(merged.output.as_deref(), Some(combined), "{parser}");
    }
}

#[test]
fn the_walk_merges_ruby_array_elements() {
    for (parser, tree) in PARSERS {
        let merged =
            merge_text(&tree, "items = [1, 2]\n", "items = [1, 2, 3]\n", "items = [0, 2]\n");
        assert_eq!(merged.outcome, ThreeWayMergeOutcome::Clean, "{parser}: {merged:?}");
        assert_eq!(merged.output.as_deref(), Some("items = [0, 2, 3]\n"), "{parser}");

        for (template, current, expected) in [
            ("items = [1, 2]\n", "items = [1]\n", "items = [1, 2]\n"),
            ("items = [1]\n", "items = []\n", "items = [1]\n"),
            ("items = [\n  1\n]\n", "items = [\n]\n", "items = [\n  1\n]\n"),
            ("items = %w[one two]\n", "items = %w[one]\n", "items = %w[one]\n"),
            ("items = 1, 2, 3\n", "items = 1, 2\n", "items = 1, 2\n"),
            (
                "ITEMS = [\n  :first,\n  :second\n]\n",
                "ITEMS = [\n  :first\n]\n",
                "ITEMS = [\n  :first,\n  :second\n]\n",
            ),
        ] {
            assert_eq!(
                merge_text_two_way(&tree, template, current).as_deref(),
                Ok(expected),
                "{parser}, {template:?}",
            );
        }
    }
}

#[test]
fn keeps_ruby_data_outside_the_statement_walk() {
    for (parser, tree) in PARSERS {
        for (template, current, expected) in [
            (
                "def added = 1\n",
                "__END__\ncurrent data\n",
                "def added = 1\n__END__\ncurrent data\n",
            ),
            ("def added = 1\n", "__END__", "def added = 1\n__END__"),
            (
                "def base = 1\ndef added = 2\n__END__\ntemplate data\n",
                "def base = 3\n__END__\ncurrent data\n",
                "def base = 3\ndef added = 2\n__END__\ncurrent data\n",
            ),
            (
                "def base = 1\n__END__\ntemplate data\n",
                "def base = 3\n",
                "def base = 3\n__END__\ntemplate data\n",
            ),
            (
                "def existing = 1\ndef added = 1\n",
                "x = <<~TEXT\n__END__\nTEXT\ndef existing = 2\n",
                "x = <<~TEXT\n__END__\nTEXT\ndef existing = 2\ndef added = 1\n",
            ),
        ] {
            assert_eq!(
                merge_text_two_way(&tree, template, current).as_deref(),
                Ok(expected),
                "{parser}, {template:?}",
            );
        }
    }
}

#[test]
fn keeps_heredoc_bodies_with_their_opening_statement() {
    for (parser, tree) in PARSERS {
        let result = merge_text_two_way(
            &tree,
            "data = <<~TEXT\n  template\nTEXT\ndef added = 1\n",
            "data = <<~TEXT\n  current\nTEXT\n",
        );
        assert_eq!(
            result.as_deref(),
            Ok("data = <<~TEXT\n  current\nTEXT\ndef added = 1\n"),
            "{parser}",
        );
        let result =
            merge_text_two_way(&tree, "def added = 1\n", "data = <<~TEXT\n  current\nTEXT\n");
        assert_eq!(
            result.as_deref(),
            Ok("def added = 1\ndata = <<~TEXT\n  current\nTEXT\n"),
            "{parser}",
        );
    }
}

#[test]
fn matches_a_ruby_method_with_an_inline_visibility_modifier() {
    for (parser, tree) in PARSERS {
        let inline = "class A\n  private def hidden = :current\nend\n";
        let public = "class A\n  def hidden = :template\nend\n";
        assert_eq!(merge_text_two_way(&tree, public, inline).as_deref(), Ok(inline), "{parser}",);
    }
}

#[test]
fn a_block_that_declares_methods_keeps_their_visibility() {
    for (parser, tree) in PARSERS {
        for open in ["included do", "class_methods do", "Widget.class_eval do"] {
            let template =
                format!("{open}\n  def shown = 1\n\n  private\n\n  def secret = 1\nend\n");
            let destination = format!("{open}\n  private\n\n  def secret = 2\nend\n");
            let expected =
                format!("{open}\n  def shown = 1\n\n  private\n\n  def secret = 2\nend\n");
            assert_eq!(
                merge_text_two_way(&tree, &template, &destination).as_deref(),
                Ok(expected.as_str()),
                "{parser}, {open}"
            );
        }
    }
}

#[test]
fn a_bare_module_function_does_not_capture_other_methods() {
    let template = "module A\n  module_function\n\n  def helper = 1\nend\n";
    let destination = "module A\n  def plain = 1\nend\n";
    let expected = "module A\n  def plain = 1\n  module_function\n\n  def helper = 1\nend\n";
    for (parser, tree) in PARSERS {
        assert_eq!(
            merge_text_two_way(&tree, template, destination).as_deref(),
            Ok(expected),
            "{parser}"
        );
        assert_eq!(
            merge_text_two_way(&tree, destination, template).as_deref(),
            Ok(expected),
            "{parser}"
        );
    }
}

#[test]
fn a_visibility_switch_is_not_added_without_a_method() {
    let template = "class A\n  private\n\n  def secret = 2\nend\n";
    let destination = "class A\n  def secret = 1\nend\n";
    for (parser, tree) in PARSERS {
        assert_eq!(
            merge_text_two_way(&tree, template, destination).as_deref(),
            Ok(destination),
            "{parser}"
        );
    }
}

#[test]
fn a_preferred_template_replaces_a_method_of_another_visibility() {
    let mode =
        MergeMode::TwoWay { prefer_template: true, add_template_only: true, add_items: true };
    for (parser, tree) in PARSERS {
        for (template, destination, expected) in [
            (
                "class A\n  private\n\n  def moved = 2\nend\n",
                "class A\n  def kept = 1\n\n  def moved = 1\nend\n",
                "class A\n  def kept = 1\n  private\n\n  def moved = 2\nend\n",
            ),
            (
                "class A\n  def moved = 2\nend\n",
                "class A\n  private\n\n  def moved = 1\n\n  def kept = 1\nend\n",
                "class A\n  def moved = 2\n  private\n\n  def kept = 1\nend\n",
            ),
        ] {
            let sources = MergeSources { base: "", ours: destination, theirs: template };
            let (ours, theirs) = (tree(destination).unwrap(), tree(template).unwrap());
            let accepted = |text: &str| {
                tree(text).is_ok_and(|output| identities_kept(&output, &ours, &theirs))
            };
            let merged = merge_with_floor(sources, Some((None, &ours, &theirs)), mode, &accepted);
            assert_eq!(merged.floor, None, "{parser}");
            assert_eq!(merged.output, expected, "{parser}");
        }
    }
}

#[test]
fn a_preferred_template_keeps_private_when_add_template_only_is_false() {
    let mode =
        MergeMode::TwoWay { prefer_template: true, add_template_only: false, add_items: true };
    let template = "class A\n  private\n\n  def moved = 2\n  def extra = 3\nend\n";
    let destination = "class A\n  def kept = 1\n\n  def moved = 1\nend\n";
    let expected = "class A\n  def kept = 1\n  private\n\n  def moved = 2\nend\n";
    for (parser, tree) in PARSERS {
        let sources = MergeSources { base: "", ours: destination, theirs: template };
        let (ours, theirs) = (tree(destination).unwrap(), tree(template).unwrap());
        let accepted =
            |text: &str| tree(text).is_ok_and(|output| identities_kept(&output, &ours, &theirs));
        let merged = merge_with_floor(sources, Some((None, &ours, &theirs)), mode, &accepted);
        assert_eq!(merged.floor, None, "{parser}");
        assert_eq!(merged.output, expected, "{parser}");
    }
}

#[test]
fn a_preferred_template_replaces_attr_reader_and_define_method_visibility() {
    let mode =
        MergeMode::TwoWay { prefer_template: true, add_template_only: true, add_items: true };
    let template = "class A\n  private\n\n  attr_reader :secret\nend\n";
    let destination = "class A\n  def kept = 1\n\n  attr_reader :secret\nend\n";
    let expected = "class A\n  def kept = 1\n  private\n\n  attr_reader :secret\nend\n";
    for (parser, tree) in PARSERS {
        let sources = MergeSources { base: "", ours: destination, theirs: template };
        let (ours, theirs) = (tree(destination).unwrap(), tree(template).unwrap());
        let accepted =
            |text: &str| tree(text).is_ok_and(|output| identities_kept(&output, &ours, &theirs));
        let merged = merge_with_floor(sources, Some((None, &ours, &theirs)), mode, &accepted);
        assert_eq!(merged.floor, None, "{parser}");
        assert_eq!(merged.output, expected, "{parser}");
    }
}

#[test]
fn struct_new_and_class_new_blocks_merge_methods() {
    for open in ["Point = Struct.new(:x, :y) do", "Widget = Class.new do"] {
        let template = format!("{open}\n  def from_template = 1\nend\n");
        let destination = format!("{open}\n  def from_destination = 2\nend\n");
        let expected =
            format!("{open}\n  def from_template = 1\n  def from_destination = 2\nend\n");
        for (parser, tree) in PARSERS {
            assert_eq!(
                merge_text_two_way(&tree, &template, &destination).as_deref(),
                Ok(expected.as_str()),
                "{parser}, {open}"
            );
        }
    }
}

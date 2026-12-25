package core

import (
	"bytes"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"runtime"
	"testing"
)

// A parser host written in Go: core calls back into go/parser across the C
// FFI and accepts the tree it returns. The projection is deliberately small
// (the file and its top-level declarations); it proves the callback path, not
// a complete Go syntax mapping.

const goHostID = "go-binding-test.go-parser"

type goParserHost struct{ calls int }

func (*goParserHost) Name() string      { return goHostID }
func (*goParserHost) Version() string   { return runtime.Version() }
func (*goParserHost) Initialize() error { return nil }
func (*goParserHost) Shutdown() error   { return nil }

func (*goParserHost) Descriptor() (ParserProviderDescriptor, error) {
	return ParserProviderDescriptor{
		ID: goHostID, Family: "native", Runtime: "go", Package: "go/parser",
		PackageVersion: runtime.Version(), Parser: "go/parser", ParserVersion: runtime.Version(),
		Languages: []string{"go"}, Dialects: []string{},
		Contracts:    []string{"structuredmerge.parse-result/v1"},
		Capabilities: []string{"source_spans"}, ProbeID: "go.parser.import",
		Metadata: map[string]json.RawMessage{}, Extensions: []NativeExtension{},
	}, nil
}

func (*goParserHost) ProbeBatch(request ProbeBatchRequest) (ProbeBatchResult, error) {
	items := make([]ParserProbeResult, len(request.Items))
	for index := range items {
		items[index] = ParserProbeResult{Available: true, Loadable: true}
	}
	return ProbeBatchResult{Items: items}, nil
}

func (host *goParserHost) ParseBatch(request ParseBatchRequest) (ParseBatchResult, error) {
	host.calls++
	items := make([]ParseOutput, 0, len(request.Items))
	for _, item := range request.Items {
		if item.Source == nil {
			return ParseBatchResult{}, fmt.Errorf("request %s has no source", item.RequestID)
		}
		data := item.Source.Bytes
		fset := token.NewFileSet()
		file, err := parser.ParseFile(fset, "source.go", data, parser.ParseComments)
		if err != nil {
			return ParseBatchResult{}, err
		}
		// Points are derived from byte offsets, so a position at the end of
		// the file lands on the line after the final newline, as core expects.
		point := func(offset int) *SourcePoint {
			row := bytes.Count(data[:offset], []byte("\n"))
			return &SourcePoint{Row: uint(row), Column: uint(offset - 1 - bytes.LastIndexByte(data[:offset], '\n'))}
		}
		span := func(start, end int) *SourceSpan {
			return &SourceSpan{
				Range:      &ByteRange{StartByte: uint(start), EndByte: uint(end)},
				StartPoint: point(start), EndPoint: point(end),
			}
		}
		offset := func(pos token.Pos) int { return fset.Position(pos).Offset }
		node := func(id, kind string, span *SourceSpan, parent *string) ParseNode {
			return ParseNode{
				ID: id, Kind: kind, NativeType: kind, Role: NodeRoleStructural, Named: true,
				Span: span, ParentID: parent, Children: []ChildEdge{},
				SemanticRoles: []string{}, UnsupportedFeatures: []string{},
				Extensions: []NativeExtension{}, Metadata: map[string]json.RawMessage{},
			}
		}
		root := node("n0", "source_file", span(0, len(data)), nil)
		nodes := []ParseNode{root}
		for index, decl := range file.Decls {
			kind := "declaration"
			if _, ok := decl.(*ast.FuncDecl); ok {
				kind = "function_declaration"
			}
			id := fmt.Sprintf("n%d", index+1)
			nodes = append(nodes, node(id, kind, span(offset(decl.Pos()), offset(decl.End())), Ptr("n0")))
			nodes[0].Children = append(nodes[0].Children, ChildEdge{NodeID: id, Index: uint64(index)})
		}
		items = append(items, ParseOutput{
			RequestID: item.RequestID, Source: item.Source.Descriptor, Ok: true, RootID: Ptr("n0"),
			Nodes: nodes, Comments: []ParseComment{}, Diagnostics: []ParseDiagnostic{},
			Extensions: []NativeExtension{}, Metadata: map[string]json.RawMessage{},
		})
	}
	return ParseBatchResult{Items: items}, nil
}

func TestParserHostParsesThroughGoCallbacks(t *testing.T) {
	host := &goParserHost{}
	if err := RegisterParserHostPlugin(host); err != nil {
		t.Fatalf("register host: %v", err)
	}
	registered := true
	defer func() {
		if registered {
			if err := UnregisterParserHostPlugin(goHostID); err != nil {
				t.Errorf("unregister host: %v", err)
			}
		}
	}()

	text := "package demo\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(\"hi\")\n}\n"
	sum := sha256.Sum256([]byte(text))
	request := ParseRequest{
		Schema: "structuredmerge.parse-request/v1", RequestID: "go-host", Language: "go",
		Source: &SourceInput{
			Descriptor: &SourceDescriptor{
				SourceID: "source", Role: SourceRoleSource, ByteLength: uint64(len(text)),
				Sha256: hex.EncodeToString(sum[:]), Encoding: SourceEncodingUTF8, LineEndings: &LineEndings{Lf: 7}, FinalNewline: true,
			},
			Bytes: []byte(text),
		},
		Selection: &ParserSelection{BackendID: Ptr(goHostID), Preference: []string{}, RequiredCapabilities: []string{}},
		Options:   &ParseOptions{},
		Metadata:  map[string]json.RawMessage{},
	}
	limits := ParseLimits{MaxBatchItems: 1, MaxInputBytes: 1 << 20, MaxNodes: 1000, MaxDiagnostics: 20}

	results, err := ParseSources([]ParseRequest{request}, limits)
	if err != nil {
		t.Fatalf("parse sources: %v", err)
	}
	if host.calls != 1 {
		t.Fatalf("host parse calls = %d, want 1", host.calls)
	}
	if len(results) != 1 || results[0].Backend == nil || results[0].Backend.ID != goHostID {
		t.Fatalf("unexpected backend: %+v", results)
	}
	parsed := results[0].Parsed
	if parsed == nil || !parsed.Ok || len(parsed.Nodes) != 3 {
		t.Fatalf("unexpected parse: %+v", parsed)
	}
	if got := parsed.Nodes[2].Kind; got != "function_declaration" {
		t.Fatalf("last node kind %q, want function_declaration", got)
	}

	if err := UnregisterParserHostPlugin(goHostID); err != nil {
		t.Fatalf("unregister host: %v", err)
	}
	registered = false
	if _, err := ParseSources([]ParseRequest{request}, limits); err == nil {
		t.Fatalf("parse succeeded after the host was unregistered")
	}
	if host.calls != 1 {
		t.Fatalf("host parse calls after unregister = %d, want 1", host.calls)
	}
}

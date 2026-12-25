package core

import (
	"crypto/sha256"
	"encoding/hex"
	"testing"
)

// Smoke coverage for the generated cgo binding: one typed operation crosses
// the C FFI in each direction. CI prepares the JSON grammar first, so the
// parser is registered cache-only and never downloads during the test.

func smokeSource(role SourceRole, text string) OperationSource {
	sum := sha256.Sum256([]byte(text))
	return OperationSource{
		SourceID: string(role), Role: role, Content: Ptr(text), Encoding: "utf-8",
		ByteLength: uint64(len(text)), Sha256: hex.EncodeToString(sum[:]),
	}
}

func smokeMerge2(t *testing.T, incoming, current string) *OperationResult {
	t.Helper()
	parser, err := RegisterCachedLanguagePackParser("go-binding-smoke-json", "json")
	if err != nil {
		t.Fatalf("register parser: %v", err)
	}
	defer func() {
		if err := UnregisterParserProvider(parser.ID); err != nil {
			t.Errorf("unregister parser: %v", err)
		}
	}()
	result, err := ExecuteOperation(OperationRequest{
		Schema:    "structuredmerge.operation-request/v1",
		RequestID: "go-binding-smoke",
		Operation: NewOperationPolicyMerge2(DirectionalMergePolicy{
			DirectionalMerge: "template-into-current", RenderPolicy: "source-preserving",
		}),
		Sources: map[SourceRole]OperationSource{
			SourceRoleIncoming: smokeSource(SourceRoleIncoming, incoming),
			SourceRoleCurrent:  smokeSource(SourceRoleCurrent, current),
		},
		ProviderSelection: &MergeProviderSelection{
			ProviderID: Ptr("kernel.json"), Family: Ptr("json"),
			Dialect: Ptr("json"), ProfileID: Ptr("kernel.json.nested.v1"), RequiredCapabilities: []string{"merge2"},
		},
		ParserSelection: &OperationParserSelection{Backend: Ptr(parser.ID)},
	}, ParseLimits{MaxBatchItems: 3, MaxInputBytes: 1 << 20, MaxNodes: 100000, MaxDiagnostics: 100})
	if err != nil {
		t.Fatalf("execute operation: %v", err)
	}
	return result
}

func TestBindingSmokeJSONMerge2(t *testing.T) {
	result := smokeMerge2(t, "{\n  \"a\": 1,\n  \"b\": 2\n}\n", "{\n  \"a\": 3\n}\n")
	if !result.Ok || result.Output == nil {
		t.Fatalf("merge failed: %+v", result.Diagnostics)
	}
	if want := "{\n  \"a\": 3,\n  \"b\": 2\n}\n"; *result.Output != want {
		t.Fatalf("output %q, want %q", *result.Output, want)
	}
}

func TestBindingSmokeRejectsInvalidCurrent(t *testing.T) {
	result := smokeMerge2(t, "{\"a\": 1}\n", "{\"a\": 1,}\n")
	if result.Ok || result.Output != nil || len(result.Diagnostics) == 0 {
		t.Fatalf("expected a fail-closed parse diagnostic, got ok=%v output=%v", result.Ok, result.Output)
	}
	diagnostic := result.Diagnostics[0].Canonical
	if diagnostic == nil || diagnostic.Category != PortableCategoryParseError {
		t.Fatalf("unexpected diagnostic: %+v", result.Diagnostics[0])
	}
}

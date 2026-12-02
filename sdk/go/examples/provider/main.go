// Package main is an example wac plugin that registers a callable "echo"
// service. It targets the Flat ABI in sdk/ABI.md, not the Component Model
// preview in src/generated/.
package main

import "github.com/lasertsole/wac/sdk/go/wac"

// The current core-wasm host looks for these exports:
//
//	apply   () -> i32   (0 means success)
//	dispose () -> i32
//
// A provider export registered with provide(name, exportFn) must have the
// signature (arg_handle: i32) -> i32, as echoFn does below.
//
// To materialize the exports, use a toolchain that understands //export:
//
//	Go 1.24+ reactor library:
//	  GOOS=wasip1 GOARCH=wasm go build -buildmode=c-shared -o provider.wasm ./examples/provider
//	  (replace the //export markers below with //go:wasmexport)
//	TinyGo:
//	  tinygo build -target=wasi -o provider.wasm ./examples/provider
//
// The //export markers are ordinary comments to the Go compiler, so a plain
// GOOS=wasip1 GOARCH=wasm go build ./examples/provider still compiles.

//export apply
func apply() int32 {
	wac.Log("wac-go example provider: apply")
	wac.Provide("echo", "echoFn")
	return 0
}

//export dispose
func dispose() int32 {
	wac.Log("wac-go example provider: dispose")
	return 0
}

//export echoFn
func echoFn(arg uint32) uint32 {
	return arg
}

func main() {}

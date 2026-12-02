(module
  (import "wac" "get"          (func $get      (param i32 i32) (result i32)))
  (import "wac" "call"         (func $call     (param i32 i32) (result i32)))
  (import "wac" "provide"      (func $provide  (param i32 i32 i32 i32) (result i32)))
  (import "wac" "resource_new" (func $res_new  (param i32 i32) (result i32)))
  (import "wac" "emit"         (func $emit     (param i32 i32 i32)))
  (memory (export "memory") 1)

  (data (i32.const 0)  "web_search")
  (data (i32.const 16) "rust-query")
  (data (i32.const 48) "probe_result")
  (data (i32.const 80) "turn")

  (func (export "apply") (result i32)
    (local $svc i32) (local $arg i32) (local $res i32)
    (local.set $svc (call $get (i32.const 0) (i32.const 10)))
    (if (i32.eqz (local.get $svc)) (then (return (i32.const 1))))
    (local.set $arg (call $res_new (i32.const 16) (i32.const 10)))
    ;; CALL THE OTHER WASM'S FUNCTION
    (local.set $res (call $call (local.get $svc) (local.get $arg)))
    (if (i32.eqz (local.get $res)) (then (return (i32.const 2))))
    (call $provide (i32.const 48) (i32.const 12) (i32.const 48) (i32.const 12)) drop
    (call $emit (i32.const 80) (i32.const 4) (local.get $res))
    (i32.const 0)
  )
  (func (export "dispose") (result i32) (i32.const 0))
)

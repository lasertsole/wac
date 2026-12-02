(module
  (import "wac" "provide"       (func $provide    (param i32 i32 i32 i32) (result i32)))
  (import "wac" "resource_read" (func $res_read   (param i32 i32) (result i32)))
  (import "wac" "resource_new"  (func $res_new    (param i32 i32) (result i32)))
  (import "wac" "effect"        (func $effect     (param i32 i32) (result i32)))
  (import "wac" "on"            (func $on         (param i32 i32 i32 i32) (result i32)))
  (import "wac" "log"           (func $log        (param i32 i32)))
  (memory (export "memory") 1)

  (data (i32.const 0)   "web_search")
  (data (i32.const 16)  "do_search")
  (data (i32.const 32)  "torched")
  (data (i32.const 64)  "result:found-by-provider")
  (data (i32.const 128) "cleanup")
  (data (i32.const 160) "turn")
  (data (i32.const 192) "on_turn")

  (func (export "apply") (result i32)
    (call $provide (i32.const 0) (i32.const 10) (i32.const 16) (i32.const 9)) drop
    (call $effect (i32.const 128) (i32.const 7)) drop
    (call $on (i32.const 160) (i32.const 4) (i32.const 192) (i32.const 6)) drop
    (i32.const 0)
  )

  ;; THE service function — consumer calls this, in THIS plugin's store.
  (func (export "do_search") (param $arg i32) (result i32)
    (call $res_read (local.get $arg) (i32.const 32)) drop
    (call $res_new (i32.const 64) (i32.const 25))
  )

  (func (export "on_turn") (param $arg i32)
    (call $log (i32.const 64) (i32.const 25))
  )
  (func (export "cleanup") (call $log (i32.const 128) (i32.const 7)))
  (func (export "dispose") (result i32) (i32.const 0))
)

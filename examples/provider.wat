
(module
  (import "wac" "resource_new" (func $res_new (param i32 i32) (result i32)))
  (import "wac" "provide" (func $provide (param i32 i32 i32) (result i32)))
  (import "wac" "log" (func $log (param i32 i32)))
  (memory (export "memory") 1)

  (data (i32.const 0) "web_search")   ;; ptr=0 len=10
  (data (i32.const 16) "provider-online") ;; ptr=16 len=15

  (func (export "apply") (result i32)
    (local $handle i32)
    ;; handle = resource_new(payload_ptr=16, len=15)
    (local.set $handle (call $res_new (i32.const 16) (i32.const 15)))
    ;; log a startup line (ptr=16,len=15)
    (call $log (i32.const 16) (i32.const 15))
    ;; provide("web_search", handle)
    (call $provide (i32.const 0) (i32.const 10) (local.get $handle))
    drop
    (i32.const 0)
  )
  (func (export "dispose") (result i32) (i32.const 0))
)

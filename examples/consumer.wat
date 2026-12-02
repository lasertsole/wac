
(module
  (import "wac" "get" (func $get (param i32 i32) (result i32)))
  (import "wac" "log" (func $log (param i32 i32)))
  (memory (export "memory") 1)

  (data (i32.const 0) "web_search")
  (data (i32.const 32) "consumer-ok")

  (func (export "apply") (result i32)
    (local $h i32)
    (local.set $h (call $get (i32.const 0) (i32.const 10)))
    (if (result i32) (i32.eqz (local.get $h))
      (then (i32.const 1))          ;; no service -> failure
      (else
        (call $log (i32.const 32) (i32.const 11))
        (i32.const 0)))
  )
  (func (export "dispose") (result i32) (i32.const 0))
)

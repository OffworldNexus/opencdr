(module
  (import "env" "memory" (memory i64 1 16))
  (import "opencdr" "write" (func $write (param i64 i64) (result i32)))
  (import "opencdr" "read" (func $read (param i64 i64) (result i32)))
  (data (i64.const 0) "AAAA")
  (func (export "write") (param i64 i64) (result i32) local.get 0 local.get 1 call $write)
  (func (export "read") (param i64 i64) (result i32) local.get 0 local.get 1 call $read)
)

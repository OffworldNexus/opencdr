(module
  (import "env" "memory" (memory 1 16 shared))
  (func (export "wait_forever") (result i32) i32.const 0 i32.const 0 i64.const -1 memory.atomic.wait32)
  (func (export "wait_1ms") (result i32) i32.const 0 i32.const 0 i64.const 1000000 memory.atomic.wait32)
)

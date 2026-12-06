(module
  (import "env" "memory" (memory 65536 65536))
  (import "opencdr" "write" (func $write (param i32 i32) (result i32)))
  (import "opencdr" "read" (func $read (param i32 i32) (result i32)))
  (import "opencdr" "reenter" (func $reenter (param i32 i32) (result i32)))
  (func (export "write") (param i32 i32) (result i32) local.get 0 local.get 1 call $write)
  (func (export "read") (param i32 i32) (result i32) local.get 0 local.get 1 call $read)
  (func (export "grow") (param i32) (result i32) local.get 0 memory.grow)
  (func (export "grow_write") (param $pages i32) (param $ptr i32) (param $len i32) (result i32)
    local.get $pages memory.grow drop
    local.get $ptr i32.const 0x44434241 i32.store
    local.get $ptr local.get $len call $write)
  (func (export "reenter") (param i32 i32) (result i32) local.get 0 local.get 1 call $reenter)
)

import Verify.Core

def code : Reject → Nat
  | .truncated => 0
  | .tooManyFrames => 1
  | .badTag => 2
  | .nonCanonical => 3
  | .trailingBytes => 4

def main : IO UInt32 := do
  let bytes ← (← IO.getStdin).read 1048576
  match verify bytes with
  | .ok n => do IO.println s!"ok {n}"; return 0
  | .error e => do IO.println s!"rejected {code e}"; return 3

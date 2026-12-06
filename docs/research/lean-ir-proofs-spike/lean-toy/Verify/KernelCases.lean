import Verify.Core
/-! Independent oracle: the Lean kernel evaluates the definitions (no C emitter, no runtime). -/
example : verify ⟨#[2, 0, 0, 0, 1, 5, 2, 7]⟩ = .ok 2 := rfl
example : verify ⟨#[1, 0, 0, 0, 9, 128]⟩ = .error .badTag := rfl
example : verify ⟨#[1, 0, 0, 0, 1, 128]⟩ = .error .nonCanonical := rfl
example : verify ⟨#[1, 0]⟩ = .error .truncated := rfl
example : verify ⟨#[0, 0, 0, 0, 7]⟩ = .error .trailingBytes := rfl
example : verify ⟨#[255, 255, 255, 255]⟩ = .error .tooManyFrames := rfl
example : verify ⟨#[0, 0, 0, 128]⟩ = .error .tooManyFrames := rfl
example : verify ⟨#[]⟩ = .error .truncated := rfl

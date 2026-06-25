use qyvenc::{check, compile_to_c, format_diagnostics};

#[test]
fn emits_c_with_restrict_for_default_noalias_reference() {
    let source = r#"
fn bump(x: &mut i32) -> void effects(mem) {
    *x = *x + 1;
    return;
}
"#;

    let c = compile_to_c("<test>", source).expect("program should compile");
    assert!(c.contains("void bump(int32_t *restrict x)"));
    assert!(c.contains("static inline int32_t qyvenc_i32_add"));
    assert!(c.contains("(*x) = qyvenc_i32_add((*x), 1);"));
}

#[test]
fn emits_c_wrapping_helpers_for_integer_arithmetic() {
    let source = r#"
fn mix(left: i64, right: i64) -> i64 effects(pure) {
    return (left * right) - left;
}
"#;

    let c = compile_to_c("<test>", source).expect("program should compile");
    assert!(c.contains("static inline int64_t qyvenc_i64_mul"));
    assert!(c.contains("static inline int64_t qyvenc_i64_sub"));
    assert!(c.contains("qyvenc_i64_sub(qyvenc_i64_mul(left, right), left)"));
    assert!(!c.contains("qyvenc_i64_add"));
}

#[test]
fn emits_c_assume_macro_for_explicit_unsafe_assumptions() {
    let source = r#"
fn bounded(value: i32) -> i32 effects(unsafe) {
    assume(value > 0);
    return value;
}
"#;

    let c = compile_to_c("<test>", source).expect("program should compile");
    assert!(c.contains("#define qyvenc_assume(condition)"));
    assert!(c.contains("qyvenc_assume((value > 0));"));
}

#[test]
fn rejects_reference_write_without_mem_effect() {
    let source = r#"
fn bump(x: &mut i32) -> void effects(pure) {
    *x = *x + 1;
    return;
}
"#;

    let errors = check("<test>", source).expect_err("reference write needs mem effect");
    let rendered = format_diagnostics("<test>", source, &errors);
    assert!(rendered.contains("requires `effects(mem)`"));
}

#[test]
fn allows_local_mutation_without_mem_effect() {
    let source = r#"
fn count() -> i32 effects(pure) {
    let mut value: i32 = 0;
    value = value + 1;
    return value;
}
"#;

    check("<test>", source).expect("local mutation is not an externally visible memory effect");
}

#[test]
fn rejects_effect_escalation() {
    let source = r#"
fn make_value(seed: i32) -> heap<i32> effects(heap) {
    return heap(seed);
}

fn main() -> i32 effects(pure) {
    let value: heap<i32> = make_value(7);
    return 0;
}
"#;

    let errors = check("<test>", source).expect_err("pure caller should reject heap callee");
    let rendered = format_diagnostics("<test>", source, &errors);
    assert!(rendered.contains("effect violation"));
    assert!(rendered.contains("requires effects(heap)"));
}

#[test]
fn rejects_heap_without_heap_effect() {
    let source = r#"
fn bad(seed: i32) -> heap<i32> effects(pure) {
    return heap(seed);
}
"#;

    let errors = check("<test>", source).expect_err("heap allocation needs heap effect");
    let rendered = format_diagnostics("<test>", source, &errors);
    assert!(rendered.contains("requires the enclosing function to declare `effects(heap)`"));
}

#[test]
fn rejects_obvious_alias_for_noalias_reference_params() {
    let source = r#"
fn pair(left: &mut i32, right: &mut i32) -> void effects(pure) {
    return;
}

fn main() -> void effects(pure) {
    let mut value: i32 = 0;
    pair(&mut value, &mut value);
    return;
}
"#;

    let errors = check("<test>", source).expect_err("same place cannot satisfy noalias refs");
    let rendered = format_diagnostics("<test>", source, &errors);
    assert!(rendered.contains("alias violation"));
    assert!(rendered.contains("value"));
}

#[test]
fn permits_alias_when_parameter_declares_alias_capability() {
    let source = r#"
fn pair(alias left: &mut i32, alias right: &mut i32) -> void effects(pure) {
    return;
}

fn main() -> void effects(pure) {
    let mut value: i32 = 0;
    pair(&mut value, &mut value);
    return;
}
"#;

    check("<test>", source).expect("explicit alias capability should permit duplicate place");
}

#[test]
fn rejects_duplicate_noalias_reference_locals() {
    let source = r#"
fn main() -> void effects(pure) {
    let mut value: i32 = 0;
    let first: &mut i32 = &mut value;
    let second: &mut i32 = &mut value;
    return;
}
"#;

    let errors = check("<test>", source).expect_err("duplicate noalias local borrow should fail");
    let rendered = format_diagnostics("<test>", source, &errors);
    assert!(rendered.contains("alias violation"));
    assert!(rendered.contains("first"));
}

#[test]
fn releases_noalias_reference_locals_at_block_end() {
    let source = r#"
fn main() -> void effects(pure) {
    let mut value: i32 = 0;
    if true {
        let first: &mut i32 = &mut value;
    }
    let second: &mut i32 = &mut value;
    return;
}
"#;

    check("<test>", source).expect("borrow should end with its lexical block");
}

#[test]
fn rejects_call_borrow_while_noalias_local_is_active() {
    let source = r#"
fn takes(x: &mut i32) -> void effects(pure) {
    return;
}

fn main() -> void effects(pure) {
    let mut value: i32 = 0;
    let active: &mut i32 = &mut value;
    takes(&mut value);
    return;
}
"#;

    let errors = check("<test>", source).expect_err("active noalias local should block call arg");
    let rendered = format_diagnostics("<test>", source, &errors);
    assert!(rendered.contains("already held by noalias mutable reference `active`"));
}

#[test]
fn rejects_reference_local_initialized_from_existing_reference() {
    let source = r#"
fn main() -> void effects(pure) {
    let mut value: i32 = 0;
    let first: &mut i32 = &mut value;
    let second: &mut i32 = first;
    return;
}
"#;

    let errors = check("<test>", source).expect_err("reference copies would create aliases");
    let rendered = format_diagnostics("<test>", source, &errors);
    assert!(rendered.contains("must be initialized by a fresh borrow"));
}

#[test]
fn rejects_literal_zero_divisor() {
    let source = r#"
fn bad(value: i32) -> i32 effects(unsafe) {
    return value / 0;
}
"#;

    let errors = check("<test>", source).expect_err("literal zero divisor should fail");
    let rendered = format_diagnostics("<test>", source, &errors);
    assert!(rendered.contains("division or remainder by literal zero"));
}

#[test]
fn rejects_dynamic_divisor_without_unsafe_effect() {
    let source = r#"
fn divide(value: i32, divisor: i32) -> i32 effects(pure) {
    return value / divisor;
}
"#;

    let errors = check("<test>", source).expect_err("dynamic divisor requires unsafe effect");
    let rendered = format_diagnostics("<test>", source, &errors);
    assert!(rendered.contains("requires `effects(unsafe)`"));
}

#[test]
fn permits_dynamic_divisor_with_unsafe_effect() {
    let source = r#"
fn divide(value: i32, divisor: i32) -> i32 effects(unsafe) {
    return value / divisor;
}
"#;

    check("<test>", source).expect("unsafe effect explicitly accepts dynamic divisor risk");
}

#[test]
fn permits_nonzero_literal_divisor_in_pure_code() {
    let source = r#"
fn reduce(value: i32) -> i32 effects(pure) {
    return value % 97;
}
"#;

    check("<test>", source).expect("nonzero literal divisor should remain pure and fast");
}

#[test]
fn rejects_assume_without_unsafe_effect() {
    let source = r#"
fn bounded(value: i32) -> i32 effects(pure) {
    assume(value > 0);
    return value;
}
"#;

    let errors = check("<test>", source).expect_err("assume is an unsafe optimization contract");
    let rendered = format_diagnostics("<test>", source, &errors);
    assert!(rendered.contains("`assume` requires `effects(unsafe)`"));
}

#[test]
fn rejects_non_bool_assume_condition() {
    let source = r#"
fn bounded(value: i32) -> i32 effects(unsafe) {
    assume(value);
    return value;
}
"#;

    let errors = check("<test>", source).expect_err("assume condition must be bool");
    let rendered = format_diagnostics("<test>", source, &errors);
    assert!(rendered.contains("`assume` condition must be bool"));
}

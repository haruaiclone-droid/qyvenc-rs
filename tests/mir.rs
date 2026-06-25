use qyvenc::lower_to_mir;
use qyvenc::mir::{AccessMode, AliasPolicy, MirExprKind, MirStmt, StorageClass};

#[test]
fn lowers_reference_parameters_to_backend_noalias_facts() {
    let source = r#"
fn bump(x: &mut i32, y: &i32) -> void effects(mem) {
    *x = *x + *y;
    return;
}
"#;

    let mir = lower_to_mir("<test>", source).expect("program should lower");
    let bump = &mir.functions[0];

    assert!(!bump.facts.is_pure);
    assert!(!bump.facts.may_allocate_heap);
    assert!(bump.facts.may_mutate_memory);
    assert_eq!(bump.params[0].facts.alias_policy, AliasPolicy::NoAlias);
    assert_eq!(bump.params[0].facts.access, AccessMode::ReadWrite);
    assert_eq!(bump.params[0].facts.storage, StorageClass::Reference);
    assert!(bump.params[0].facts.backend_noalias());
    assert_eq!(bump.params[1].facts.alias_policy, AliasPolicy::NoAlias);
    assert_eq!(bump.params[1].facts.access, AccessMode::ReadOnly);
}

#[test]
fn lowers_explicit_alias_parameter_without_backend_noalias() {
    let source = r#"
fn read_twice(alias x: &i32, alias y: &i32) -> i32 effects(pure) {
    return *x + *y;
}
"#;

    let mir = lower_to_mir("<test>", source).expect("program should lower");
    let read_twice = &mir.functions[0];

    assert_eq!(
        read_twice.params[0].facts.alias_policy,
        AliasPolicy::MayAlias
    );
    assert!(!read_twice.params[0].facts.backend_noalias());
    assert_eq!(
        read_twice.params[1].facts.alias_policy,
        AliasPolicy::MayAlias
    );
    assert!(!read_twice.params[1].facts.backend_noalias());
}

#[test]
fn lowers_heap_effects_and_alloc_expressions() {
    let source = r#"
fn make_value(seed: i32) -> heap<i32> effects(heap) {
    return heap(seed);
}
"#;

    let mir = lower_to_mir("<test>", source).expect("program should lower");
    let make_value = &mir.functions[0];

    assert!(make_value.facts.may_allocate_heap);
    assert!(!make_value.facts.is_pure);

    let MirStmt::Return { value: Some(value) } = &make_value.body[0] else {
        panic!("expected return value");
    };
    assert!(value.facts.may_allocate_heap);
    assert!(matches!(value.kind, MirExprKind::HeapAlloc(_)));
}

#[test]
fn rejects_invalid_program_before_mir_lowering() {
    let source = r#"
fn bad(seed: i32) -> heap<i32> effects(pure) {
    return heap(seed);
}
"#;

    let errors = lower_to_mir("<test>", source).expect_err("invalid code should not lower");
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("requires the enclosing function"))
    );
}

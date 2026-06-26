use qyvenc::compile_to_llvm_ir;

#[test]
fn emits_noalias_and_readonly_attributes_from_mir_facts() {
    let source = r#"
fn bump(x: &mut i32, y: &i32) -> void effects(pure) {
    *x = *x + *y;
    return;
}
"#;

    let ir = compile_to_llvm_ir("<test>", source).expect("program should compile to LLVM IR");
    assert!(ir.contains(
        "define void @bump(ptr noalias nocapture %x, ptr noalias nocapture readonly %y)"
    ));
    assert!(ir.contains("load i32, ptr %x"));
    assert!(ir.contains("store i32"));
}

#[test]
fn does_not_emit_noalias_for_explicit_alias_reference_params() {
    let source = r#"
fn sum(alias x: &i32, alias y: &i32) -> i32 effects(pure) {
    return *x + *y;
}
"#;

    let ir = compile_to_llvm_ir("<test>", source).expect("program should compile to LLVM IR");
    assert!(ir.contains("define i32 @sum(ptr nocapture readonly %x, ptr nocapture readonly %y)"));
    assert!(!ir.contains("define i32 @sum(ptr noalias"));
}

#[test]
fn emits_malloc_for_explicit_heap_allocation() {
    let source = r#"
fn make_value(seed: i32) -> heap<i32> effects(heap) {
    return heap(seed);
}
"#;

    let ir = compile_to_llvm_ir("<test>", source).expect("program should compile to LLVM IR");
    assert!(ir.contains("declare noalias ptr @malloc(i64)"));
    assert!(ir.contains("call ptr @malloc(i64 4)"));
    assert!(ir.contains("store i32 %seed"));
}

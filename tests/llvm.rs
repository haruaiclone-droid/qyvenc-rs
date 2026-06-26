use qyvenc::compile_to_llvm_ir;

#[test]
fn emits_noalias_and_readonly_attributes_from_mir_facts() {
    let source = r#"
fn bump(x: &mut i32, y: &i32) -> void effects(mem) {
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

#[test]
fn emits_memory_none_for_stack_only_pure_functions() {
    let source = r#"
fn add(x: i32, y: i32) -> i32 effects(pure) {
    let mut value: i32 = x + y;
    value = value + 1;
    return value;
}
"#;

    let ir = compile_to_llvm_ir("<test>", source).expect("program should compile to LLVM IR");
    assert!(ir.contains("define i32 @add(i32 %x, i32 %y) nounwind memory(none)"));
}

#[test]
fn emits_memory_read_for_readonly_reference_loads() {
    let source = r#"
fn read_value(x: &i32) -> i32 effects(pure) {
    return *x;
}
"#;

    let ir = compile_to_llvm_ir("<test>", source).expect("program should compile to LLVM IR");
    assert!(ir.contains(
        "define i32 @read_value(ptr noalias nocapture readonly %x) nounwind memory(read)"
    ));
}

#[test]
fn omits_memory_attribute_for_mutating_functions() {
    let source = r#"
fn bump(x: &mut i32) -> void effects(mem) {
    *x = *x + 1;
    return;
}
"#;

    let ir = compile_to_llvm_ir("<test>", source).expect("program should compile to LLVM IR");
    assert!(ir.contains("define void @bump(ptr noalias nocapture %x) nounwind {"));
}

#[test]
fn emits_call_site_attributes_from_callee_param_facts() {
    let source = r#"
fn read_value(x: &i32) -> i32 effects(pure) {
    return *x;
}

fn main() -> i32 effects(pure) {
    let mut value: i32 = 7;
    return read_value(&value);
}
"#;

    let ir = compile_to_llvm_ir("<test>", source).expect("program should compile to LLVM IR");
    assert!(ir.contains("call i32 @read_value(ptr noalias nocapture readonly %value.addr"));
}

#[test]
fn omits_call_site_noalias_for_alias_parameters() {
    let source = r#"
fn read_alias(alias x: &i32) -> i32 effects(pure) {
    return *x;
}

fn main() -> i32 effects(pure) {
    let mut value: i32 = 7;
    return read_alias(&value);
}
"#;

    let ir = compile_to_llvm_ir("<test>", source).expect("program should compile to LLVM IR");
    assert!(ir.contains("call i32 @read_alias(ptr nocapture readonly %value.addr"));
    assert!(!ir.contains("call i32 @read_alias(ptr noalias"));
}

#[test]
fn emits_llvm_assume_intrinsic_for_explicit_assumptions() {
    let source = r#"
fn bounded(value: i32) -> i32 effects(unsafe) {
    assume(value > 0);
    return value;
}
"#;

    let ir = compile_to_llvm_ir("<test>", source).expect("program should compile to LLVM IR");
    assert!(ir.contains("declare void @llvm.assume(i1)"));
    assert!(ir.contains("call void @llvm.assume(i1 %t"));
}

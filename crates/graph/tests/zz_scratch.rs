// temporary scratch; removed before handing back
#[test]
fn scratch() {
    let Ok(file) = std::env::var("OPS_SCRATCH") else { return };
    let src = std::fs::read_to_string(&file).unwrap();
    let out = graph_codegen::book_expand(src.parse().unwrap(), None).to_string();
    let code = match out.find("mod __graph_navigation") { Some(i) => &out[..i], None => &out[..] };
    println!("{code}");
}

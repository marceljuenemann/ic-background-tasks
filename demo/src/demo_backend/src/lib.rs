#[ic_cdk::query]
fn greet(name: String) -> String {
    format!("Hello, {}!", name)
}
  new         Creates a new project
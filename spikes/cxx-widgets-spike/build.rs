fn main() {
    cxx_build::bridge("src/lib.rs")
        .compile("rusty_bridge");
}

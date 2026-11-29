fn main() {
    // These are Emscripten linker flags; a native build of the workspace must not see them.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("emscripten") {
        return;
    }
    for arg in [
        "-sMODULARIZE=1",
        "-sEXPORT_NAME=Dram",
        "-sALLOW_MEMORY_GROWTH=1",
        "-sEXPORTED_FUNCTIONS=_main,_malloc,_free,_dram_load,_dram_tick,_dram_frame,_dram_audio,_dram_error",
        "-sEXPORTED_RUNTIME_METHODS=HEAPU8,HEAPF32,stringToUTF8,lengthBytesUTF8,UTF8ToString",
    ] {
        println!("cargo:rustc-link-arg={arg}");
    }
}

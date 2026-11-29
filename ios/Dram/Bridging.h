// The C interface of crates/dram-web/src/abi.rs, built for iOS by crates/dram-ios.
#include <stddef.h>
#include <stdint.h>

int32_t dram_load(const uint8_t *text, size_t len);
void dram_tick(uint32_t buttons);
const uint8_t *dram_frame(void);
const float *dram_audio(void);
const char *dram_error(void);

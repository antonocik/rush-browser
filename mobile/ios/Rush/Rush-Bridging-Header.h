#ifndef RUSH_BRIDGING_HEADER_H
#define RUSH_BRIDGING_HEADER_H

#include <stdint.h>

/// Starts the embedded Rust server. Returns 0 on success, -1 when the thread cannot start.
int32_t rush_start_server(uint16_t port, const char *data_dir);

#endif

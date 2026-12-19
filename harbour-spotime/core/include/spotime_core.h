/* SPDX-License-Identifier: GPL-3.0-only */
/* C ABI of spotime-core. Keep in sync with core/src/ffi.rs; message protocol in docs/ffi.md. */
#ifndef SPOTIME_CORE_H
#define SPOTIME_CORE_H

#include <stddef.h>
#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct SpotimeCore SpotimeCore;

/* Receives one UTF-8 JSON message, valid only during the call. Runs on the core thread. */
typedef void (*SpotimeEventCallback)(void *user_data, const char *json);

char *spotime_core_version(void);
/* A log line from the bridge (Qt warnings, QML errors) into the core's outputs.
 * level: "debug", "info" or anything else for warning. */
void spotime_core_log(const char *level, const char *message);
void spotime_string_free(char *s);

/* config_json: see docs/ffi.md. Returns NULL on invalid arguments. */
SpotimeCore *spotime_core_start(const char *config_json, SpotimeEventCallback callback, void *user_data);
void spotime_core_send(SpotimeCore *core, const char *request_json);
/* Blocks until the core thread has stopped; no callbacks after it returns. */
void spotime_core_stop(SpotimeCore *core);
/* For the end of the process: waits a few seconds at most. True: as spotime_core_stop. False: the
 * core thread still runs and can still call back, so keep user_data and leave with _exit. */
bool spotime_core_quit(SpotimeCore *core);

#ifdef __cplusplus
}
#endif

#endif

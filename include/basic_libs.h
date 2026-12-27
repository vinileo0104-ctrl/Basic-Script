#ifndef BASIC_LIBS_H
#define BASIC_LIBS_H

/* Basic Script Native Library SDK — ABI v2.
 * Build as a shared library and place it beside the importing .bs file.
 * Arguments (including everything nested in lists and dictionaries) are
 * borrowed for the duration of the call: do not modify or retain them.
 * Argument strings and dictionary keys are NUL-terminated.
 *
 * The interpreter copies the returned value right AFTER the callback returns,
 * so every pointer in it (strings, list items, dictionary entries) must still
 * be valid then. Never return pointers to stack memory.
 */
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#if defined(_WIN32)
  #define BS_EXPORT __declspec(dllexport)
  #define BS_CALL __cdecl
#else
  #define BS_EXPORT __attribute__((visibility("default")))
  #define BS_CALL
#endif

#ifdef __cplusplus
  #define BS_EXTERN_C extern "C"
#else
  #define BS_EXTERN_C
#endif

#define BS_ABI_VERSION 2u

typedef enum BS_Type {
    BS_TYPE_NIL = 0,
    BS_TYPE_NUMBER = 1,
    BS_TYPE_BOOL = 2,
    BS_TYPE_STRING = 3,
    BS_TYPE_ERROR = 4,
    BS_TYPE_LIST = 5,   /* ABI v2 */
    BS_TYPE_DICT = 6    /* ABI v2 */
} BS_Type;

typedef struct BS_String {
    const char *data;
    size_t length;
} BS_String;

typedef struct BS_Value BS_Value;
typedef struct BS_Pair BS_Pair;

typedef struct BS_List {
    const BS_Value *items;
    size_t length;
} BS_List;

typedef struct BS_Dict {
    const BS_Pair *entries;
    size_t length;
} BS_Dict;

struct BS_Value {
    uint32_t type;
    uint32_t reserved;
    union {
        double number;
        int32_t boolean;
        BS_String string;
        BS_List list;
        BS_Dict dict;
    } as;
};

struct BS_Pair {
    BS_String key;
    BS_Value value;
};

/* Native functions receive evaluated arguments and return one value. */
typedef BS_Value (BS_CALL *BS_NativeFunction)(const BS_Value *args,
                                              size_t arg_count,
                                              void *user_data);

/* Returns 1 on success; 0 if the name is empty or already registered.
 * The name is copied by the interpreter. */
typedef int32_t (BS_CALL *BS_RegisterFunction)(void *context,
                                                const char *name,
                                                BS_NativeFunction function,
                                                void *user_data);

typedef struct BS_API {
    uint32_t abi_version;
    uint32_t struct_size;
    void *context;
    BS_RegisterFunction register_function;
} BS_API;

/* Convenience constructors for callback return values. */
static inline BS_Value bs_nil(void) {
    BS_Value v = {0}; v.type = BS_TYPE_NIL; return v;
}
static inline BS_Value bs_number(double n) {
    BS_Value v = {0}; v.type = BS_TYPE_NUMBER; v.as.number = n; return v;
}
static inline BS_Value bs_bool(int32_t b) {
    BS_Value v = {0}; v.type = BS_TYPE_BOOL; v.as.boolean = !!b; return v;
}
static inline BS_Value bs_string(const char *s) {
    BS_Value v = {0}; v.type = BS_TYPE_STRING;
    v.as.string.data = s;
    v.as.string.length = s ? strlen(s) : 0;
    return v;
}
static inline BS_Value bs_string_n(const char *s, size_t n) {
    BS_Value v = {0}; v.type = BS_TYPE_STRING;
    v.as.string.data = s; v.as.string.length = n; return v;
}
static inline BS_Value bs_error(const char *s) {
    BS_Value v = bs_string(s); v.type = BS_TYPE_ERROR; return v;
}

/* The arrays are not copied here: see the lifetime rule at the top. */
static inline BS_Value bs_list(const BS_Value *items, size_t n) {
    BS_Value v = {0}; v.type = BS_TYPE_LIST;
    v.as.list.items = items; v.as.list.length = n; return v;
}
static inline BS_Value bs_dict(const BS_Pair *entries, size_t n) {
    BS_Value v = {0}; v.type = BS_TYPE_DICT;
    v.as.dict.entries = entries; v.as.dict.length = n; return v;
}
static inline BS_Pair bs_pair(const char *key, BS_Value value) {
    BS_Pair p;
    p.key.data = key;
    p.key.length = key ? strlen(key) : 0;
    p.value = value;
    return p;
}

/* BS_INIT also exports bs_module_abi_version, so the interpreter knows which
 * ABI the module was built for. Modules without it are treated as v1. */
#define BS_MODULE(module_name) \
    BS_EXTERN_C BS_EXPORT const char *BS_CALL bs_module_name(void) { return module_name; }
#define BS_INIT \
    BS_EXTERN_C BS_EXPORT uint32_t BS_CALL bs_module_abi_version(void) { return BS_ABI_VERSION; } \
    BS_EXTERN_C BS_EXPORT void BS_CALL bs_module_init(const BS_API *api)

#endif /* BASIC_LIBS_H */

#include "basic_libs.h"

static BS_Value add(const BS_Value *args, size_t count, void *user_data) {
    (void)user_data;
    if (count != 2 || args[0].type != BS_TYPE_NUMBER || args[1].type != BS_TYPE_NUMBER) {
        return bs_error("add() espera dois argumentos numéricos");
    }
    return bs_number(args[0].as.number + args[1].as.number);
}

static BS_Value multiply(const BS_Value *args, size_t count, void *user_data) {
    (void)user_data;
    if (count != 2 || args[0].type != BS_TYPE_NUMBER || args[1].type != BS_TYPE_NUMBER) {
        return bs_error("multiply() espera dois argumentos numéricos");
    }
    return bs_number(args[0].as.number * args[1].as.number);
}

static BS_Value version(const BS_Value *args, size_t count, void *user_data) {
    (void)args; (void)count; (void)user_data;
    /* Returned strings must remain valid until the callback returns. */
    return bs_string("mathlib 1.0");
}

BS_MODULE("mathlib")

BS_INIT {
    if (api == NULL || api->abi_version != BS_ABI_VERSION) return;
    api->register_function(api->context, "add", add, NULL);
    api->register_function(api->context, "multiply", multiply, NULL);
    api->register_function(api->context, "mathlib_version", version, NULL);
}

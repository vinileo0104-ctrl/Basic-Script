#include <windows.h>
#include <stdlib.h>
#include "basic_libs.h"

static BS_Value sys_run(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count != 1 || args[0].type != BS_TYPE_STRING)
        return bs_error("sys_run(comando) espera uma string");

    wchar_t cmd[8192];
    if (!MultiByteToWideChar(CP_UTF8, 0, args[0].as.string.data, -1, cmd, 8192))
        return bs_error("sys_run: comando inválido ou longo demais");

    return bs_number((double)_wsystem(cmd));
}

BS_MODULE("syslib")

BS_INIT {
    if (api == NULL || api->abi_version != BS_ABI_VERSION) return;
    api->register_function(api->context, "sys_run", sys_run, NULL);
}
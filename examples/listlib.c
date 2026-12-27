/* Exemplo ABI v2: recebe e retorna listas e dicionários.
 * Linux:   gcc -shared -fPIC -I../include listlib.c -o listlib.so
 * Windows: gcc -shared -I..\include listlib.c -o listlib.dll
 */
#include "basic_libs.h"

/* soma([1, 2, 3]) -> 6 */
static BS_Value BS_CALL soma(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count != 1 || args[0].type != BS_TYPE_LIST) return bs_error("soma espera uma lista");
    double total = 0;
    for (size_t i = 0; i < args[0].as.list.length; i++) {
        const BS_Value *item = &args[0].as.list.items[i];
        if (item->type != BS_TYPE_NUMBER) return bs_error("soma: a lista deve ter só números");
        total += item->as.number;
    }
    return bs_number(total);
}

/* ponto(x, y) -> {nome, coords}. Buffers static continuam válidos após o return. */
static BS_Value BS_CALL ponto(const BS_Value *args, size_t count, void *ud) {
    static BS_Value coords[2];
    static BS_Pair entries[2];
    (void)ud;
    if (count != 2) return bs_error("ponto(x, y) espera 2 argumentos");
    if (args[0].type != BS_TYPE_NUMBER || args[1].type != BS_TYPE_NUMBER)
        return bs_error("ponto(x, y) espera números");
    coords[0] = args[0];
    coords[1] = args[1];
    entries[0] = bs_pair("nome", bs_string("P"));
    entries[1] = bs_pair("coords", bs_list(coords, 2));
    return bs_dict(entries, 2);
}

BS_MODULE("listlib")

BS_INIT {
    if (api == NULL || api->abi_version != BS_ABI_VERSION) return;
    api->register_function(api->context, "soma", soma, NULL);
    api->register_function(api->context, "ponto", ponto, NULL);
}

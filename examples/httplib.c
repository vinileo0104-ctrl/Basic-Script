#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <winhttp.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include "basic_libs.h"

#pragma comment(lib, "winhttp.lib")

/* Buffer dinâmico reaproveitado entre chamadas para manter a string válida até o retorno */
static char *response_buf = NULL;
static size_t response_cap = 0;
static int last_status = 0;

static int ensure_capacity(size_t needed) {
    if (needed <= response_cap) return 1;
    size_t new_cap = response_cap == 0 ? 4096 : response_cap * 2;
    while (new_cap < needed) new_cap *= 2;
    char *new_buf = (char *)realloc(response_buf, new_cap);
    if (!new_buf) return 0;
    response_buf = new_buf;
    response_cap = new_cap;
    return 1;
}

static BS_Value do_request(const wchar_t *method, const char *url_utf8,
                           const char *body_utf8, size_t body_len,
                           const char *headers_utf8) {
    last_status = 0;

    int wlen = MultiByteToWideChar(CP_UTF8, 0, url_utf8, -1, NULL, 0);
    if (wlen <= 0) return bs_error("http: URL inválida");

    wchar_t *wurl = (wchar_t *)malloc(wlen * sizeof(wchar_t));
    if (!wurl) return bs_error("http: falha de memória");
    MultiByteToWideChar(CP_UTF8, 0, url_utf8, -1, wurl, wlen);

    URL_COMPONENTS uc;
    memset(&uc, 0, sizeof(uc));
    uc.dwStructSize = sizeof(uc);
    uc.dwHostNameLength = (DWORD)-1;
    uc.dwUrlPathLength = (DWORD)-1;
    uc.dwExtraInfoLength = (DWORD)-1;

    if (!WinHttpCrackUrl(wurl, 0, 0, &uc)) {
        free(wurl);
        return bs_error("http: formato de URL inválido (use http:// ou https://)");
    }

    wchar_t host[256];
    if (uc.dwHostNameLength >= 256) {
        free(wurl);
        return bs_error("http: nome do host muito longo");
    }
    wcsncpy(host, uc.lpszHostName, uc.dwHostNameLength);
    host[uc.dwHostNameLength] = L'\0';

    /* Monta path + query string */
    size_t path_len = uc.dwUrlPathLength + uc.dwExtraInfoLength;
    wchar_t *path = (wchar_t *)malloc((path_len + 2) * sizeof(wchar_t));
    if (!path) {
        free(wurl);
        return bs_error("http: falha de memória");
    }
    if (path_len == 0) {
        wcscpy(path, L"/");
    } else {
        wcsncpy(path, uc.lpszUrlPath, uc.dwUrlPathLength);
        if (uc.dwExtraInfoLength > 0) {
            wcsncpy(path + uc.dwUrlPathLength, uc.lpszExtraInfo, uc.dwExtraInfoLength);
        }
        path[path_len] = L'\0';
    }

    HINTERNET hSession = WinHttpOpen(L"BasicScript-HTTP/1.0",
                                     WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                                     WINHTTP_NO_PROXY_NAME,
                                     WINHTTP_NO_PROXY_BYPASS, 0);
    if (!hSession) {
        free(path); free(wurl);
        return bs_error("http: falha ao iniciar sessão WinHTTP");
    }

    HINTERNET hConnect = WinHttpConnect(hSession, host, uc.nPort, 0);
    if (!hConnect) {
        WinHttpCloseHandle(hSession);
        free(path); free(wurl);
        return bs_error("http: falha ao conectar no servidor");
    }

    DWORD flags = (uc.nScheme == INTERNET_SCHEME_HTTPS) ? WINHTTP_FLAG_SECURE : 0;
    HINTERNET hRequest = WinHttpOpenRequest(hConnect, method, path,
                                            NULL, WINHTTP_NO_REFERER,
                                            WINHTTP_DEFAULT_ACCEPT_TYPES, flags);
    if (!hRequest) {
        WinHttpCloseHandle(hConnect);
        WinHttpCloseHandle(hSession);
        free(path); free(wurl);
        return bs_error("http: falha ao abrir requisição");
    }

    /* Cabeçalhos opcionais (ex: "Content-Type: application/json\r\nAuthorization: Bearer ...") */
    wchar_t *wheaders = NULL;
    if (headers_utf8 && headers_utf8[0] != '\0') {
        int hlen = MultiByteToWideChar(CP_UTF8, 0, headers_utf8, -1, NULL, 0);
        if (hlen > 0) {
            wheaders = (wchar_t *)malloc(hlen * sizeof(wchar_t));
            if (wheaders) {
                MultiByteToWideChar(CP_UTF8, 0, headers_utf8, -1, wheaders, hlen);
                WinHttpAddRequestHeaders(hRequest, wheaders, (DWORD)-1L,
                                         WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE);
            }
        }
    }

    BOOL sent = WinHttpSendRequest(hRequest,
                                   WINHTTP_NO_ADDITIONAL_HEADERS, 0,
                                   (LPVOID)body_utf8, (DWORD)body_len,
                                   (DWORD)body_len, 0);
    if (!sent || !WinHttpReceiveResponse(hRequest, NULL)) {
        if (wheaders) free(wheaders);
        WinHttpCloseHandle(hRequest);
        WinHttpCloseHandle(hConnect);
        WinHttpCloseHandle(hSession);
        free(path); free(wurl);
        return bs_error("http: erro de rede ou timeout na requisição");
    }

    /* Captura o HTTP Status Code (200, 404, 500, etc.) */
    DWORD status_code = 0;
    DWORD status_size = sizeof(status_code);
    WinHttpQueryHeaders(hRequest,
                        WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                        WINHTTP_HEADER_NAME_BY_INDEX,
                        &status_code, &status_size, WINHTTP_NO_HEADER_INDEX);
    last_status = (int)status_code;

    /* Lê o corpo da resposta em blocos */
    size_t total_read = 0;
    if (!ensure_capacity(1)) {
        if (wheaders) free(wheaders);
        WinHttpCloseHandle(hRequest);
        WinHttpCloseHandle(hConnect);
        WinHttpCloseHandle(hSession);
        free(path); free(wurl);
        return bs_error("http: falha de memória");
    }
    response_buf[0] = '\0';

    DWORD avail = 0;
    while (WinHttpQueryDataAvailable(hRequest, &avail) && avail > 0) {
        if (!ensure_capacity(total_read + avail + 1)) {
            if (wheaders) free(wheaders);
            WinHttpCloseHandle(hRequest);
            WinHttpCloseHandle(hConnect);
            WinHttpCloseHandle(hSession);
            free(path); free(wurl);
            return bs_error("http: resposta grande demais para a memória");
        }
        DWORD read_now = 0;
        if (WinHttpReadData(hRequest, response_buf + total_read, avail, &read_now)) {
            total_read += read_now;
        }
    }
    response_buf[total_read] = '\0';

    if (wheaders) free(wheaders);
    WinHttpCloseHandle(hRequest);
    WinHttpCloseHandle(hConnect);
    WinHttpCloseHandle(hSession);
    free(path);
    free(wurl);

    return bs_string_n(response_buf, total_read);
}

/* http_get(url) ou http_get(url, headers) */
static BS_Value http_get(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count < 1 || count > 2 || args[0].type != BS_TYPE_STRING)
        return bs_error("http_get(url, [headers]) espera 1 ou 2 strings");
    const char *headers = (count == 2 && args[1].type == BS_TYPE_STRING)
                          ? args[1].as.string.data : NULL;
    return do_request(L"GET", args[0].as.string.data, NULL, 0, headers);
}

/* http_post(url, body) ou http_post(url, body, headers) */
static BS_Value http_post(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count < 2 || count > 3 || args[0].type != BS_TYPE_STRING || args[1].type != BS_TYPE_STRING)
        return bs_error("http_post(url, body, [headers]) espera strings");
    const char *headers = (count == 3 && args[2].type == BS_TYPE_STRING)
                          ? args[2].as.string.data : "Content-Type: application/json";
    return do_request(L"POST", args[0].as.string.data,
                      args[1].as.string.data, args[1].as.string.length, headers);
}

/* http_put(url, body, [headers]) */
static BS_Value http_put(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count < 2 || count > 3 || args[0].type != BS_TYPE_STRING || args[1].type != BS_TYPE_STRING)
        return bs_error("http_put(url, body, [headers]) espera strings");
    const char *headers = (count == 3 && args[2].type == BS_TYPE_STRING)
                          ? args[2].as.string.data : "Content-Type: application/json";
    return do_request(L"PUT", args[0].as.string.data,
                      args[1].as.string.data, args[1].as.string.length, headers);
}

/* http_delete(url, [headers]) */
static BS_Value http_delete(const BS_Value *args, size_t count, void *ud) {
    (void)ud;
    if (count < 1 || count > 2 || args[0].type != BS_TYPE_STRING)
        return bs_error("http_delete(url, [headers]) espera 1 ou 2 strings");
    const char *headers = (count == 2 && args[1].type == BS_TYPE_STRING)
                          ? args[1].as.string.data : NULL;
    return do_request(L"DELETE", args[0].as.string.data, NULL, 0, headers);
}

/* http_status() -> retorna o código HTTP da última requisição (ex: 200, 201, 404) */
static BS_Value http_status(const BS_Value *args, size_t count, void *ud) {
    (void)args; (void)count; (void)ud;
    return bs_number((double)last_status);
}

BS_MODULE("httplib")

BS_INIT {
    if (api == NULL || api->abi_version != BS_ABI_VERSION) return;
    api->register_function(api->context, "http_get", http_get, NULL);
    api->register_function(api->context, "http_post", http_post, NULL);
    api->register_function(api->context, "http_put", http_put, NULL);
    api->register_function(api->context, "http_delete", http_delete, NULL);
    api->register_function(api->context, "http_status", http_status, NULL);
}

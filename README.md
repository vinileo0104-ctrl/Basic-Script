# Exemplo de biblioteca nativa C

Este exemplo usa `include/basic_libs.h` (ABI v1). Compile a biblioteca e coloque o arquivo resultante ao lado do programa `.bs` que fará o import.

Linux:

```sh
gcc -std=c11 -Wall -Wextra -fPIC -shared -I../../include mathlib.c -o mathlib.so
```

macOS:

```sh
clang -std=c11 -Wall -Wextra -fPIC -dynamiclib -I../../include mathlib.c -o mathlib.dylib
```

Windows (MinGW-w64):

```bat
gcc -std=c11 -Wall -Wextra -shared -I..\..\include mathlib.c -o mathlib.dll
```

Crie `main.bs` na mesma pasta de `mathlib`:

```bs
import mathlib

print(add(10, 20))
print(multiply(6, 7))
print(mathlib_version())
```

O nome em `import mathlib` não inclui extensão. O interpretador procura `mathlib.dll`, `mathlib.so` ou `mathlib.dylib` conforme a plataforma.

## ABI v2

- Tipos suportados: `nil`, `number`, `bool`, `string`, `error`, `list` (`BS_TYPE_LIST`) e `dict` (`BS_TYPE_DICT`).
- Chaves de dicionário são strings; o interpretador as envia em ordem alfabética.
- Tudo o que o callback recebe é emprestado: não modifique nem guarde após o retorno.
- O valor retornado é copiado **depois** que o callback retorna. Strings, itens e entradas precisam continuar válidos; nunca retorne memória da pilha.
- Limites por valor: 64 níveis de aninhamento e 1.000.000 de elementos.
- Bibliotecas compiladas com a SDK v1 continuam funcionando, sem listas nem dicionários. Para usar a v2, recompile com o novo header.
- Uma biblioteca v2 precisa do interpretador 1.5.0 ou superior.
- `BS_API` só é válido durante `bs_module_init`; não guarde seu ponteiro.
- Funções nativas são registradas globalmente pelo nome. Evite colisões com funções padrão ou outros módulos.
- Bibliotecas nativas executam código com os privilégios do processo. Importe apenas arquivos confiáveis.

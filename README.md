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

## ABI v1

- Tipos suportados: `nil`, `number`, `bool`, `string` e `error`.
- Strings recebidas pelo callback são emprestadas e não devem ser guardadas após o retorno.
- A string retornada deve permanecer válida até o callback retornar; o interpretador copia o conteúdo imediatamente. Literais de string e buffers estáticos são adequados.
- Arrays e dicionários ainda não atravessam a ABI v1.
- `BS_API` só é válido durante `bs_module_init`; não guarde seu ponteiro.
- Funções nativas são registradas globalmente pelo nome. Evite colisões com funções padrão ou outros módulos.
- Bibliotecas nativas executam código com os privilégios do processo. Importe apenas arquivos confiáveis.

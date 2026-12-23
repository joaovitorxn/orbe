# Orbe

Lançador de jogos para Windows. Reúne numa só biblioteca os jogos instalados por vários launchers, com uma interface inspirada no PlayOnline Viewer.

![Tela inicial](docs/inicio.png)

![Biblioteca](docs/biblioteca.png)

![Launchers](docs/launchers.png)

![Biblioteca em capas, tema escuro](docs/tema-escuro.png)

As imagens são do modo de demonstração (`orbe.exe --demo`), com uma biblioteca inventada. As capas reais que aparecem nelas vêm do cache local da Steam e pertencem aos respectivos donos; não fazem parte do projeto. Sem a Steam, a demonstração usa desenhos feitos para o projeto.

## Launchers compatíveis

Steam, Epic Games, Xbox, GOG, EA App, Ubisoft Connect, Battle.net e Riot Games. Também é possível adicionar jogos à mão, apontando para um `.exe` ou um atalho.

Estado atual:

- A detecção foi confirmada em uma instalação real apenas para Steam, Xbox e Battle.net.
- Epic Games, GOG, EA App, Ubisoft Connect e Riot Games foram escritos a partir dos formatos conhecidos dos arquivos e ainda não foram testados em uma instalação real.
- O controle físico só foi testado em parte.
- A contagem de tempo ainda não foi testada com um jogo real.

## O que faz

- Biblioteca em lista ou em capas, ordenada por recentes, nome ou horas.
- Filtros por launcher, favoritos, repetidos e ocultos; o mesmo jogo em dois launchers pode aparecer como um item só.
- Busca, favoritos, renomear e ocultar jogos.
- Abre os jogos pelo launcher de cada um ou direto pelo executável.
- Conta o tempo de jogo observando os processos em execução. Na Steam, também lê as horas que a própria Steam registra.
- Teclado, mouse e controle, com teclado na tela.
- Oito temas de cor, em modo claro, escuro ou seguindo o Windows.
- Seis idiomas: português (Brasil), inglês, espanhol, japonês, coreano e chinês simplificado.
- Sons e música, tela cheia, escala da interface e opção de abrir com o Windows.

## Instalação

1. Baixe `orbe-0.1.0-windows-x64.zip` na página de releases.
2. Extraia para uma pasta qualquer.
3. Execute `orbe.exe`.

O programa não é assinado digitalmente, por isso o Windows SmartScreen pode avisar na primeira execução. Nesse caso, clique em "Mais informações" e em "Executar assim mesmo". O arquivo `.sha256` da release permite conferir o download.

## Dados e privacidade

- Os dados do Orbe (banco `orbe.db` e capas escolhidas por você) ficam em `%LOCALAPPDATA%\Orbe`.
- Os arquivos e as entradas de registro dos launchers são apenas lidos.
- No registro, o Orbe só escreve se você ligar "Abrir com o Windows" (chave `Run` do usuário).
- O código do Orbe não faz requisições de rede. Os launchers que ele abre continuam usando a rede normalmente.

Para remover, desligue "Abrir com o Windows", apague a pasta do programa e `%LOCALAPPDATA%\Orbe`.

## Compilar

Requisitos: Windows, Rust (testado com 1.100.1, toolchain `x86_64-pc-windows-msvc`) e as ferramentas de compilação C++ do Visual Studio com o Windows SDK.

```
cargo build --release
```

O executável fica em `target\release\orbe.exe`. Para gerar o zip de distribuição, sem caminhos da sua máquina no executável, use `scripts\pacote.ps1`.

## Créditos

- Fonte M PLUS Rounded 1c, sob a SIL Open Font License 1.1.
- Ícones de Epic Games, GOG, EA, Ubisoft, Battle.net e Riot Games: formas do [Simple Icons](https://simpleicons.org) (CC0 1.0).
- Símbolos de Steam e Xbox: a partir de SVGs que a própria Steam instala.
- Os desenhos de capa da demonstração e os sons foram feitos para o projeto.
- Na demonstração, se a Steam estiver instalada, alguns jogos mostram a arte que ela já guardou no computador (só leitura). Essa arte pertence aos respectivos donos e não vem com o Orbe; neste repositório, aparece só nas capturas de tela acima.
- Bibliotecas Rust e respectivas licenças em [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

Os nomes e as marcas pertencem aos respectivos donos. O Orbe não tem vínculo com Valve, Epic Games, Microsoft, GOG, Electronic Arts, Ubisoft, Blizzard, Riot Games nem com a Square Enix (PlayOnline).

## Licença

O código do Orbe é distribuído sob a GNU General Public License, versão 3 (GPL-3.0-only). O texto completo está em [LICENSE](LICENSE). Fontes, bibliotecas e demais itens de terceiros mantêm as suas próprias licenças.

## In English

Orbe is a Windows game launcher written in Rust with gpui. It gathers games installed through Steam, Epic Games, Xbox, GOG, EA App, Ubisoft Connect, Battle.net and Riot Games, plus games you add by `.exe`, into one library, with an interface inspired by the PlayOnline Viewer. Only Steam, Xbox and Battle.net detection has been confirmed on a real install so far. The interface is available in six languages, including English. The executable is not code-signed. Orbe's code is licensed under GPL-3.0-only. The screenshots show an invented demo library; the real cover art in them is read from the local Steam cache, belongs to its owners and is not part of the project (without Steam, the demo uses drawings made for it).

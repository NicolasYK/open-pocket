# Open Pocket

Organize as finanças pessoais em uma pasta. O Open Pocket mostra quanto entrou, quanto saiu e quais categorias concentraram os gastos do mês. Os lançamentos ficam em um banco SQLite ao lado do executável.

![Tela inicial do Open Pocket com dados ilustrativos](docs/visao-geral.png)

## Baixar e abrir

1. Abra a [página da versão mais recente](https://github.com/NicolasYK/open-pocket/releases/latest).
2. Em **Assets**, baixe `open-pocket-windows-x86_64.exe` para Windows ou `open-pocket-ubuntu-x86_64` para Ubuntu Desktop de 64 bits.
3. Crie uma pasta pessoal, por exemplo **Documentos/Open Pocket**, e mova o arquivo para lá.
4. No Windows, abra o executável. No Ubuntu, abra **Propriedades → Permissões**, permita executar o arquivo como programa e abra-o. Pelo terminal, use `chmod +x open-pocket-ubuntu-x86_64` e depois `./open-pocket-ubuntu-x86_64`.

O sistema precisa de uma sessão gráfica e de um driver compatível com GPUI. Escolha uma pasta com permissão de escrita. Para levar os dados a outro computador, feche a aplicação e copie a pasta inteira. Ao trocar de sistema, use o executável correspondente no destino.

## Primeiros passos

![Demonstração de abertura do formulário e registro de uma despesa no Open Pocket](docs/registrar-despesa.gif)

- Em **Configurações → Editar preferências**, informe sua renda líquida e o dia do recebimento. Use **0** para receber no último dia de cada mês.
- Em **Visão geral → Nova despesa**, descreva o gasto, informe o valor, confira a data e escolha uma categoria.
- Em **Despesas**, alterne entre a ordem cronológica e o agrupamento por categoria. Use **Registrar receita** para entradas avulsas.
- Em **Recorrentes**, escolha **Mensal** para uma assinatura ou **Parcelado** para uma compra. Na compra parcelada, informe o **valor total**. Os vencimentos ocorridos com o aplicativo fechado são lançados na próxima abertura.
- Em **Categorias**, acompanhe os percentuais e crie grupos para despesas que deseja acompanhar separadamente.

## Backup, restauração e atualização

Em **Configurações → Exportar backup**, o aplicativo cria um arquivo JSON com seus dados na pasta do executável. Guarde uma cópia em um local seguro. Para restaurar, coloque o arquivo `open-pocket-backup-….json` na pasta do aplicativo, clique em **Atualizar lista**, selecione **Importar** e confira o nome antes de confirmar. O Open Pocket cria outra cópia dos registros atuais antes da substituição.

Em **Sobre → Verificar atualização**, o aplicativo consulta a versão publicada no GitHub. Para atualizar, feche o Open Pocket e substitua o executável na pasta onde está `open-pocket.sqlite3`. O backup contém dados financeiros legíveis. Compartilhe apenas arquivos com dados fictícios.

## Executar a partir do código-fonte

Este caminho compila o projeto localmente e dispensa baixar os executáveis da release. Instale o Rust estável de 64 bits e o Git. No Windows, use o toolchain MSVC, o Visual Studio Build Tools com **Desenvolvimento para desktop com C++**, Windows SDK, CMake e LLVM. No Ubuntu 24.04, instale as ferramentas e os cabeçalhos de desenvolvimento:

```sh
sudo apt update
sudo apt install build-essential clang cmake pkg-config libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libxcb-xkb-dev libxcb-randr0-dev libxcb-shape0-dev libxcb-xfixes0-dev libwayland-dev libvulkan-dev libasound2-dev libssl-dev libzstd-dev
```

Em ambos os sistemas:

```sh
git clone https://github.com/NicolasYK/open-pocket.git
cd open-pocket
cargo run --locked --release
```

O executável e os dados desta execução ficam em `target/release/`. Para testar a lógica financeira, execute `cargo test --locked --release`. O código está disponível sob a [licença MIT](LICENSE).

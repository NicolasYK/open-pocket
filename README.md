# Open Pocket

Organize as finanças pessoais em uma pasta. O Open Pocket mostra quanto entrou, quanto saiu e quais categorias concentraram os gastos do mês. Os lançamentos ficam em um banco SQLite ao lado do executável.

![Tela inicial do Open Pocket com dados ilustrativos](docs/visao-geral.png)

## O que mudou na 0.3.0

A [versão 0.3.0](https://github.com/NicolasYK/open-pocket/releases/tag/v0.3.0) está disponível para Windows e Ubuntu Desktop de 64 bits. Baixe apenas o arquivo do seu sistema.

![Tutorial da 0.3.0 com exemplo de receitas, despesas e economia mensal](docs/tutorial.png)

O tutorial tem seis etapas. Selecione uma delas na barra lateral do guia ou avance com **Próximo**. Em **Receitas**, os campos monetários mostram o prefixo R$ e o recebimento permite escolher um dia específico ou o último dia do mês.

Em **Visão geral → Nova receita**, registre um Pix, reembolso ou transferência. Confira as cinco últimas entradas até o mês selecionado ou abra **Receitas** para consultar todo o histórico. A reserva de emergência é um valor de referência e não altera o saldo.

![Planejamento mensal e histórico de entradas](docs/receitas.png)

Em **Configurações**, escolha Jade, Oceano, Íris ou Retrô e combine a paleta com o modo Claro, Escuro ou Sistema. A escolha é salva ao clicar.

![Prévia das quatro paletas e opções de aparência](docs/temas.png)

![Ícones de categoria e seleção automática](docs/editar-categoria.png)

As seis novas categorias são **Pet**, **Presentes**, **Serviços**, **Educação**, **Cuidados pessoais** e **Internet**. Com **Automático pelo nome**, Alimentação usa talheres, Casa usa uma casa e Cursos usa um capelo. Se um ícone tiver sido escolhido manualmente, clique no lápis e selecione **Automático pelo nome** para voltar à sugestão.

Em **Categorias**, clique no lápis para mudar o nome, escolher entre 17 ícones ou remover a categoria. Se houver despesas ou compromissos, escolha outra categoria antes de clicar em **Transferir e remover**. O histórico é mantido. Para excluir a última categoria, crie outra primeiro.

**Antes de atualizar para a 0.3.0**, exporte um backup, feche o aplicativo e guarde uma cópia da pasta. A primeira abertura atualiza o banco automaticamente. A 0.2.0 e as compilações de desenvolvimento anteriores não abrem o novo formato.

## Baixar e abrir

1. Abra a [página da versão mais recente](https://github.com/NicolasYK/open-pocket/releases/latest).
2. Em **Assets**, baixe `open-pocket-windows-x86_64.exe` para Windows ou `open-pocket-ubuntu-x86_64` para Ubuntu Desktop de 64 bits.
3. Crie uma pasta pessoal, por exemplo **Documentos/Open Pocket**, e mova o arquivo para lá.
4. No Windows, abra o executável. No Ubuntu, abra **Propriedades → Permissões**, permita executar o arquivo como programa e abra-o. Pelo terminal, use `chmod +x open-pocket-ubuntu-x86_64` e depois `./open-pocket-ubuntu-x86_64`.

O sistema precisa de uma sessão gráfica e de um driver compatível com GPUI. Escolha uma pasta com permissão de escrita. Para levar os dados a outro computador, feche a aplicação e copie a pasta inteira. Ao trocar de sistema, use o executável correspondente no destino.

## Primeiros passos

![Demonstração do formulário de despesas, calendário e relatórios](docs/registrar-despesa.gif)

- Em **Receitas**, informe sua renda líquida e o dia do recebimento. Escolha **Dia** e digite o número ou selecione **Último dia do mês**. Clique em **Salvar preferências**.
- Em **Visão geral → Nova despesa**, descreva o gasto, informe o valor, confira a data e escolha uma categoria.
- **Despesas** e **Receitas** mostram os dez lançamentos mais recentes. Clique em **Mostrar mais** para consultar os próximos dez.
- Em **Despesas**, alterne entre a ordem cronológica e o agrupamento por categoria. Use a busca para localizar um gasto pelo nome. Registre entradas avulsas em **Registrar receita** e confira os valores em **Receitas**.
- Em **Recorrentes**, escolha **Mensal** para uma assinatura ou **Parcelado** para uma compra. Na compra parcelada, informe o **valor total**. Os vencimentos ocorridos com o aplicativo fechado são lançados na próxima abertura.
- Em **Categorias**, acompanhe os percentuais e crie grupos para despesas que deseja acompanhar separadamente.

## Como comparar meses e anos

Abra **Calendário** e clique em um mês para ver o saldo naquele período. Na **Visão geral**, a linha indica o saldo acumulado. As barras da esquerda mostram as receitas e as da direita, as despesas. Clique no nome do mês abaixo do gráfico para consultar os valores. Os seis meses continuam visíveis para você voltar ao período anterior. Use **Pausar** para interromper a animação.

![Gráfico de economia mensal e valores por período](docs/relatorios.png)

Em **Relatórios**, escolha **Mensal** ou **Anual**. Selecione uma barra para conferir o valor exato. As barras acima do zero mostram economia positiva e as de baixo mostram déficit. Um ponto no eixo indica que o resultado foi zero. O gráfico anual mostra até oito anos recentes. Os demais continuam na lista.

A economia é o que entrou menos o que saiu no período. Se você começou com R$ 500,00, recebeu R$ 1.000,00 e gastou R$ 1.100,00, a economia foi negativa em R$ 100,00 e o saldo final foi R$ 400,00. O período atual inclui apenas os lançamentos até hoje.

<details>
<summary>Ver o tema escuro</summary>

![Visão geral em tema escuro](docs/escuro.png)

</details>

## Backup, restauração e atualização

Em **Configurações → Exportar backup**, o aplicativo cria um arquivo JSON com seus dados na pasta do executável. Guarde uma cópia em um local seguro. Para restaurar, coloque o arquivo `open-pocket-backup-….json` na pasta do aplicativo, clique em **Atualizar lista**, selecione **Importar** e confira o nome antes de confirmar. O Open Pocket cria outra cópia dos registros atuais antes da substituição.

Em **Configurações → Sobre o Open Pocket → Verificar atualização**, o aplicativo consulta a versão publicada no GitHub. Para atualizar, feche o Open Pocket e substitua o executável na pasta onde está `open-pocket.sqlite3`. O backup contém dados financeiros legíveis. Compartilhe apenas arquivos com dados fictícios.

## Executar a partir do código-fonte

Este caminho compila o projeto localmente e dispensa baixar os executáveis da release. Instale o Rust estável de 64 bits e o Git. No Windows, use o toolchain MSVC, o Visual Studio Build Tools com **Desenvolvimento para desktop com C++**, Windows SDK, CMake e LLVM. No Ubuntu 24.04, instale as ferramentas e os cabeçalhos de desenvolvimento:

```sh
sudo apt update
sudo apt install meson ninja-build bison m4 curl build-essential clang cmake pkg-config libfontconfig1-dev libxkbcommon-dev libxkbcommon-x11-dev libxcb1-dev libxcb-xkb-dev libxcb-randr0-dev libxcb-shape0-dev libxcb-xfixes0-dev libwayland-dev libvulkan-dev libasound2-dev libssl-dev libzstd-dev
```

Nos dois sistemas, execute os comandos abaixo no terminal.

```sh
git clone --branch v0.3.0 https://github.com/NicolasYK/open-pocket.git
cd open-pocket
cargo run --locked --release
```

No Ubuntu, a compilação de release baixa o código da libxkbcommon, confere o SHA-256 e incorpora as bibliotecas de teclado. Para reutilizar bibliotecas estáticas já compiladas, defina `POCKET_XKB` com o diretório dos três arquivos `.a` de xkbcommon, xkbcommon-x11 e xcb-xkb.

O executável e os dados desta execução ficam em `target/release/`. Para testar a lógica financeira, execute `cargo test --locked --release`. O código está disponível sob a [licença MIT](LICENSE).

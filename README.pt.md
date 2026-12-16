# aiSuited

[English](README.md) · [Español](README.es.md) · **Português**

O aiSuited é um tracker gratuito para revisar suas próprias mãos de pôquer depois da sessão. Importe um histórico concluído, veja quantas vezes você tomou determinada decisão e reveja as mãos que deram origem à estatística. A biblioteca fica no seu computador. Ewald Mahr (Spewtard), jogador, professor e desenvolvedor, criou o aiSuited com a ajuda das sugestões de alunos e amigos.

## Instalação no Windows ou Linux

Escolha o **aiSuited** para usar a interface completa ou o **aiSuited Lite** para uma interface em preto e branco, sem transparências nem animações. As duas edições são instaladas separadamente, leem os mesmos formatos de histórico e calculam as mesmas estatísticas.

- [Guia de download em português](https://aisuited.net/pt/baixar) · [Instaladores e somas de verificação da versão mais recente](https://github.com/fastestShipper/aisuited-descargas/releases/latest)
- Windows PowerShell — `irm https://aisuited.net/install.ps1 | iex` · Lite — `irm https://aisuited.net/lite.ps1 | iex`
- Linux — `curl -fsSL https://aisuited.net/install.sh | sh` · Lite — `curl -fsSL https://aisuited.net/lite.sh | sh`

Os scripts verificam a soma SHA-256 antes da instalação e dispensam permissões de administrador.

## Busque nas suas mãos

No **Resumo**, escreva «Paguei no river e perdi.» ou toque em um dos exemplos. Com a biblioteca vazia, **Abrir quatro mãos de exemplo** usa a amostra temporária. A busca lê as mãos concluídas de todo o perfil local. Confira as condições e a contagem antes de escolher **Ver mãos**. Você pode corrigir a frase, editar o filtro ou restringir a última busca com «Agora NLHE».

A busca roda no seu computador e não usa IA, agente, conexão nem conta. É uma gramática fixa para as frases e a gíria de pôquer listadas no [glossário](GLOSARIO.md) (em espanhol), como «RFI HJ 20-30bb», «Fold BB vs cbet flop» ou «3bet pot, x/c en el flop y x/r en turn», e para combinações delas. O espanhol tem o vocabulário mais amplo, e os acentos são opcionais. Termos comuns de pôquer em inglês também funcionam, por exemplo «Show me hands where I called on the river and lost». O português funciona só com um conjunto limitado de palavras, como «Paguei no river e perdi». Nomes de mês com ano («enero 2026») só são lidos em espanhol. Frases em alemão, chinês e russo não são entendidas: nesses idiomas da interface, o aplicativo sugere abreviações curtas em inglês, como «call river lost».

Não é conversa livre. A busca não calcula stack efetivo, fase de bolha, ICM, textura da mesa nem tamanhos de aposta. Se uma palavra ou condição não for reconhecida, a busca não aplica nenhum filtro, mostra quais palavras não entendeu e oferece **Criar filtro**. Negações como «não» ou «nunca» e combinações sem suporte também não aplicam filtro e pedem que você confira as condições. Excluir potes 3-bet é possível, como em «BB 20-40bb sem botes 3bet». O stack é o seu no início da mão, o pote mínimo é o pote final antes de ser pago e o PKO exige um nome de torneio que o identifique como progressivo.

Em **Resumo → Cenários**, você pode buscar por nome, autor ou condições e testar as 46 frases de exemplo do glossário. A lista de frases de exemplo aparece quando a interface está em espanhol. Depois de buscar, escolha **Salvar cenário** para reutilizar o filtro ou **Compartilhar cenário** para copiá-lo. Confira o nome e as datas antes de enviar. O texto inclui as condições e o nome, sem mãos nem resultados. Quem o receber pode colá-lo em **Importar cenário**, ver quantas mãos coincidem na própria biblioteca e salvá-lo mesmo que ainda não tenha mãos.

## Compartilhe uma decisão

Abra uma mão concluída em **Replayer → Compartilhar mão**. Em **Conteúdo**, escolha uma decisão para perguntar «O que você faria?» com todas as ações anteriores. Sua resposta, as cartas que ainda vão sair e o desfecho ficam ocultos. **Mão completa com resultado** inclui também as ações seguintes e o pagamento do pote. As duas visões mostram as suas cartas, e os jogadores aparecem pela posição, não pelo nome.

Escolha o layout na prévia. **Clássico** destaca as cartas e os valores. **Mesa** coloca o seu assento embaixo, em dourado, marca o botão com um D e mostra a posição, as fichas restantes e a aposta de cada jogador na rodada. Quem desistiu da mão aparece esmaecido. O aplicativo lembra o último layout de cada perfil, e trocar de layout mantém a decisão, o tamanho e a unidade.

Escolha Instagram Stories (vertical), WhatsApp e Discord (quadrado) ou X (horizontal). Uma mão longa é dividida em imagens numeradas que você percorre com **Anterior** e **Próximo**. **Salvar todos os PNGs** cria uma pasta nova no local que você escolher, e também é possível copiar a imagem exibida ou usar **Mostrar na pasta** depois de salvar. O aiSuited gera os arquivos localmente e não acessa suas contas.

## Revise sua primeira sessão

1. Abra a **Ajuda** para experimentar quatro mãos fictícias em uma biblioteca temporária. Para estudar suas mãos, escolha um perfil e abra um histórico concluído ou a pasta onde ele está. O aiSuited lembra as pastas autorizadas e ignora duplicatas quando você importa os arquivos novamente.
2. Escolha uma das 50 estatísticas pessoais no resumo. Veja quantas oportunidades você teve e em quantas tomou aquela ação. Abra uma mão, percorra cada rodada no replayer e marque uma decisão com uma nota para revisar depois.
3. Use a mesma seleção de mãos para estudar sessões ou torneios e aplicar filtros. Você pode salvar regras portáteis, exportar resultados em CSV e criar ou restaurar uma cópia local da biblioteca.

O gráfico de resultados separa as moedas de cash game e de torneios. Ele mostra ganhos reais, resultados com e sem showdown e, quando há dados suficientes, o ajuste de all-in para suas mãos de NLHE ou PLO4 high. A equidade pré-flop é estimada. O indicador de cobertura conta as mãos com dados suficientes. Para completar uma biblioteca antiga, importe os históricos originais novamente.

A interface e os seis exercícios de matemática estão disponíveis em português, inglês, espanhol, alemão, chinês e russo. Os guias das cinco salas e o glossário de 178 termos do WikiPoker incluído no aplicativo estão disponíveis em português, inglês e espanhol. Nos demais idiomas da interface, esses materiais aparecem em inglês. A biblioteca funciona sem conexão. [Formatos de histórico testados, em espanhol](qa/cobertura-formatos.md)

## Use o aiSuited com um agente de IA

Peça a um agente de programação instalado no seu computador para conectar-se ao aiSuited. Depois, peça que encontre mãos, crie um filtro ou ajude a revisar um torneio. O conector MCP oficial já faz parte do executável. [Guia para agentes em português](https://aisuited.net/pt/agente)

```sh
aisuited mcp instalar
```

Esse comando registra o conector nos clientes compatíveis presentes no computador, incluindo Claude Code, Codex, Grok Build, Antigravity, opencode e Hermes. Os nomes dos comandos são os mesmos em todos os idiomas. No PowerShell do Windows, use `& "$env:LOCALAPPDATA\aiSuited\aisuited.exe" mcp instalar`. Para remover o registro, execute `aisuited mcp desinstalar`. Os campos personalizados são preservados. Ao editar diretamente um arquivo de configuração existente, o conector salva uma cópia datada na mesma pasta. O Hermes usa `config.yaml`. O opencode aceita `opencode.json` e `opencode.jsonc`.

Na edição Lite, substitua `aisuited` por `aisuited-lite`. No Windows, o executável fica em `%LOCALAPPDATA%\aiSuited Lite\aisuited-lite.exe`. O conector Lite usa a biblioteca dessa edição e é registrado com seu próprio nome. Se mover o arquivo AppImage, faça o registro novamente a partir do novo local.

`aisuited mcp config` mostra as instruções de configuração manual e um bloco JSON genérico para outros clientes. O comando também verifica sistema, arquitetura, RAM e processadores lógicos disponíveis. Ele sugere a edição completa com pelo menos 7 GiB e quatro processadores lógicos disponíveis. Para máquinas com menos recursos ou dados incompletos, sugere a edição Lite. Para experimentar com mãos fictícias, use `aisuited mcp --ejemplo`.

| Ferramentas MCP | O que você pode consultar ou fazer |
| --- | --- |
| `estado`, `catalogo` | Ver perfil ativo, tamanho da biblioteca, andamento do recálculo, definições das estatísticas e campos de filtro |
| `buscar_manos` | Encontrar mãos com os filtros do aplicativo ou regras salvas |
| `leer_numeros`, `curva_resultados` | Ver contagens de ações e oportunidades, estatísticas próprias, resultados agrupados e o gráfico |
| `listar_sesiones`, `listar_torneos` | Listar sessões e torneios com os filtros para revisá-los |
| `ver_mano`, `abrir_en_replayer` | Rever uma mão passo a passo ou abri-la no replayer |
| `listar_reglas`, `probar_regla`, `guardar_regla`, `quitar_regla` | Listar, testar, salvar ou remover filtros e estatísticas próprias |
| `listar_marcas`, `marcar_decision`, `anotar_decision` | Consultar decisões marcadas, etiquetas, notas e estados de revisão |

O conector se comunica pela entrada e saída padrão e lê a biblioteca local do perfil ativo. Os dados lidos pelo agente são tratados pelo provedor desse agente. O conector pode salvar filtros, estatísticas próprias, marcações e notas. Use `--solo-lectura` para acesso somente de leitura. Ao voltar à janela do aplicativo, você verá as alterações. Na versão 0.3.3, o aplicativo e o conector usam os históricos importados sem consultar quais programas estão em execução. [Histórico de alterações](CHANGELOG.md). [Jogo limpo](https://aisuited.net/pt/jogo-limpo)

Para criar cenários com um agente, peça: «Veja se já tenho um filtro de calls perdidos no river em NLHE. Se não houver, crie um e diga quantas mãos ele encontra antes de salvar.» O [guia de cenários para agentes](skills/aisuited-escenarios/SKILL.md) (em espanhol) vem incluído no conector como o recurso `aisuited://skills/aisuited-escenarios/SKILL.md`. Se o cliente só aceitar ferramentas, o agente pode pedi-lo a `catalogo` com `{"guia":"escenarios"}`. Para buscar regras por texto, use `listar_reglas` com `{"buscar":"river NLHE"}`.

## Compile e teste

Clone o projeto com `git clone https://git.aisuited.net/aisuited` e entre na pasta com `cd aisuited`. O projeto usa Rust e Tauri 2. No Linux, instale os pacotes de desenvolvimento do GTK 3 e do WebKitGTK 4.1. No Windows, são necessários o MSVC e o WebView2. [Pré-requisitos por plataforma](https://v2.tauri.app/start/prerequisites/)

Na raiz do repositório:

```sh
cargo test --locked --no-default-features
node --test "qa/*.test.cjs"
cargo test --locked --workspace
cargo build --locked --release
```

Com `python3 qa/generar.py muestras`, você gera dois históricos de teste com quatro mãos fictícias e uma cópia em ZIP. O filtro de river deve encontrar duas mãos. Depois de importar os mesmos arquivos outra vez, a biblioteca deve continuar com quatro mãos. O script `qa/idiomas-linux.py` percorre o aplicativo com as mãos de exemplo em inglês e em português e lista trechos que ainda aparecem em espanhol.

A edição Lite usa o mesmo programa. O arquivo `escritorio/tauri.lite.conf.json` define seu identificador, executável e diretório de ícones. Para gerar o instalador, execute `cd escritorio && npx @tauri-apps/cli@2.13.0 tauri build --config tauri.lite.conf.json`. O [fluxo de compilação da versão](.github/workflows/version.yml) gera e testa as duas edições para Windows e Linux, reúne as somas em `SHA256SUMS` e testa o aplicativo instalado.

## Licença, contribuições e créditos

A [Licença Comunitária do aiSuited](LICENSE) permite usar, estudar, modificar e compartilhar o tracker gratuitamente, inclusive com seus alunos. A licença restringe a revenda e a distribuição com marca própria. O texto que rege o uso é o original em espanhol. [Tradução de referência em inglês](LICENSE.en.md)

Os guias do repositório abaixo estão em espanhol.

- [Como contribuir](CONTRIBUTING.md) com um relato de erro, uma ideia ou uma alteração de código. Use mãos fictícias nos exemplos públicos.
- [Segurança e jogo limpo](SECURITY.md) · [Tratamento dos dados e formulário de sugestões](SEGURIDAD.md)
- [Guia para desenvolvedores e agentes](AGENTS.md) · [Personalização](PERSONALIZACION.md) · [Como propor uma paleta](ui/temas/README.md)

Os leitores de histórico e o modelo de mão foram adaptados do [motor Rust do aiSuited](escritorio/LICENSE-MOTOR), do mesmo autor. A interface vem do ambiente Grafito do aiSuited. O tema Cristal identifica a origem dos efeitos de vidro do Control App em [vidrio.css](ui/vidrio.css) e [vidrio.js](ui/vidrio.js). Usa a fonte [Plus Jakarta Sans](ui/fonts/OFL-plus-jakarta.txt) e cores inspiradas no tema Liquid Glass do Omarchy. Em Aparência, você pode importar o `colors.toml` de um tema do Omarchy. Os créditos de terceiros estão na seção 10 da licença.

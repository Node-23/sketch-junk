<p align="center">
  <img src="assets/icon-256.png" alt="Ícone do V-Ray Fila de Render" width="128">
</p>

<h1 align="center">V-Ray Fila de Render</h1>

Programa para Windows que renderiza vários arquivos `.vrscene` (exportados do SketchUp com V-Ray) **em fila**, um após o outro, usando o V-Ray Standalone. Cada cena mantém as próprias configurações, então não é preciso ficar na frente do computador trocando de cena e clicando em renderizar.

## O que ele faz

- Escolhe várias cenas `.vrscene` de uma vez e reordena a fila.
- Escolhe a pasta onde as imagens serão salvas. Cada imagem leva o nome da cena.
- Formatos de saída: **EXR**, **vrimg**, **PNG**, **TIFF (.tiff)** e **TIFF (.tif)**.
- Motor: o que estiver no `.vrscene`, ou CPU, GPU (CUDA) ou GPU (RTX).
- Barra de progresso do total da fila e porcentagem da cena que está renderizando.
- Mostra o tempo de cada cena e o tempo total da fila.
- Botões para iniciar e parar a fila. Dá para pular cenas cuja imagem já existe.
- Salva um **log completo** de cada execução em `<pasta de saída>\logs`.
- Lembra o caminho do `vray.exe`, a pasta das cenas e a pasta de saída.
- **Atualiza sozinho** a partir das Releases deste repositório.

## Instalação

1. Baixe `Instalador-VRayFila.exe` na página de [Releases](https://github.com/Node-23/sketch-junk/releases).
2. Execute. Não precisa de administrador: o programa é instalado só para o seu usuário, em `%LOCALAPPDATA%\Programs\VRayFila`, com atalhos no menu Iniciar e na área de trabalho.
3. O Windows pode mostrar o aviso "editor desconhecido" (SmartScreen), porque o instalador não é assinado. Clique em **Mais informações** e depois em **Executar assim mesmo**.

## Como usar

1. No SketchUp, deixe cada cena com as configurações do V-Ray desejadas (resolução, render elements, formato de saída) e exporte um `.vrscene` por cena.
2. Abra o programa e aponte o `vray.exe` (do V-Ray Standalone ou da pasta de instalação do V-Ray).
3. Escolha a pasta de saída e o formato.
4. Clique em **Adicionar cenas** e selecione os `.vrscene`.
5. Clique em **Iniciar fila**.

### Observações importantes

- **Canais separados (render elements):** quem decide se os canais saem num arquivo único ou em arquivos separados é a configuração de Render Output **dentro do `.vrscene`**. O programa só informa ao V-Ray onde salvar a imagem. Teste com uma cena pequena e confira o resultado.
- **Texturas:** o `.vrscene` guarda os caminhos das texturas. Se for renderizar em outro computador, as texturas precisam estar acessíveis lá (use a opção de copiar assets ao exportar ou uma pasta de rede).
- **Argumentos extras:** o campo "Argumentos extras" passa qualquer parâmetro adicional ao V-Ray. Rode `vray.exe -help` para ver os disponíveis na sua versão.
- **Porcentagem da cena:** é lida do log do V-Ray. Se o formato do log for diferente do esperado, o programa mostra só "renderizando..." sem número.

## Atualizações e Releases

O programa consulta as Releases deste repositório ao abrir (e pelo botão **Buscar atualizações**). Se houver uma versão mais nova, aparece um aviso com o botão **Atualizar agora**: o programa baixa o instalador da Release, executa em modo silencioso, fecha e reabre já atualizado. Ele não atualiza enquanto uma fila está rodando.

Para funcionar, cada Release precisa:

- ter uma tag no formato `vX.Y.Z` (por exemplo, `v0.2.0`);
- ter o arquivo `Instalador-VRayFila.exe` anexado.

### Como publicar uma nova versão

1. Atualize o campo `version` no `Cargo.toml` (por exemplo, `0.2.0`) e faça commit.
2. Rode, na pasta do projeto:

   ```bash
   scripts/release.sh 0.2.0
   ```

   O script confere a versão, roda os testes, compila o `.exe` para Windows, gera o instalador, pergunta se deve publicar e então cria a tag e a Release no GitHub com o instalador anexado.

A versão instalada é comparada com a tag da Release. Só atualiza se a Release for **maior**.

## Desenvolvimento

Escrito em Rust com [egui](https://github.com/emilk/egui). Compila no Linux para Windows.

Requisitos (Arch Linux):

```bash
sudo pacman -S rustup mingw-w64-gcc
rustup default stable
rustup target add x86_64-pc-windows-gnu
yay -S nsis          # gera o instalador
```

Comandos:

```bash
cargo test                                        # testes
cargo test -- --ignored                           # inclui a consulta real ao GitHub
cargo build --release --target x86_64-pc-windows-gnu
cd installer && makensis -DVERSION=0.1.0 vray-fila.nsi   # gera dist/Instalador-VRayFila.exe
```

Estrutura:

| Caminho | Conteúdo |
| --- | --- |
| `src/main.rs` | Programa (interface, fila, log, atualização) |
| `build.rs` | Embute o ícone no `.exe` |
| `assets/` | Ícone em PNG e ICO |
| `installer/vray-fila.nsi` | Script do instalador (NSIS) |
| `scripts/release.sh` | Gera o instalador e publica a Release |

As configurações do usuário ficam em `vray-fila.json`, ao lado do `.exe` instalado.

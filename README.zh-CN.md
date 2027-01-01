[English](./README.md) | 简体中文

# hyperfine

命令行基准测试工具。

<img width="800" height="195" alt="hyperfine-demo-800" src="https://github.com/user-attachments/assets/9a5a45d3-df3f-4e0e-8cc9-5d8153f39e48" />


*（hyperfine 正在运行，对 [`mypy`](https://mypy-lang.org/) 和 [`ty`](https://ty.dev/) 进行基准测试）*


<a id="features"></a>
## 功能特性

* 对多次运行进行统计分析。
* 支持多种性能指标和硬件计数器。
* 支持任意 Shell 命令。
* 持续反馈基准测试进度与当前估算结果。
* 可在正式基准测试前执行预热运行。
* 可在每次基准测试运行前设置清缓存命令。
* 统计异常值检测，用于识别其他程序干扰和缓存效应。
* 可将结果导出为多种格式：CSV、JSON、Markdown、AsciiDoc。
* 参数化基准测试（例如变动线程数）。
* 跨平台。

<a id="usage"></a>
## 用法

<a id="basic-benchmarks"></a>
### 基础基准测试

运行基准测试时，只需调用 `hyperfine <command>...`。每个参数都是一个可执行文件及其参数。命令默认直接执行；如需使用管道、重定向、通配符等 Shell 语法，请使用 `-S`。例如：
```sh
hyperfine 'sleep 0.3'
```

Hyperfine 会自动确定每个命令的运行次数。默认情况下，它会执行*至少* 10 次基准测试运行，并估算一个使总耗时约为 3 秒的运行次数（包含 Shell 开销以及准备和收尾命令）。若要指定精确的运行次数，可使用 `-r`/`--runs` 选项：
```sh
hyperfine --runs 5 'sleep 0.3'
```

如果想比较不同程序，可以传入多个命令：
```sh
hyperfine 'hexdump file' 'xxd file'
```

命令会按输入顺序执行并展示。第一个命令是所有比较的基准；后续每个结果都会显示相对该基准的变化。

<a id="warmup-runs-and-preparation-commands"></a>
### 预热运行与准备命令

对于大量进行磁盘 I/O 的程序，磁盘缓存是冷是热会显著影响基准测试结果。

如果希望在缓存较热的情况下测试，可以使用 `-w`/`--warmup` 选项，在正式基准测试前先执行若干次程序：
```sh
hyperfine -S --warmup 3 'grep -R TODO *'
```

相反，如果希望在冷缓存下测试，可以使用 `-p`/`--prepare` 选项，在*每次*基准测试运行前执行一条特殊命令。例如，要清空 Linux 文件系统缓存，可以运行：
```sh
sync; echo 3 | sudo tee /proc/sys/vm/drop_caches
```
要将这条命令与 hyperfine 配合使用，请先调用 `sudo -v` 临时获取 sudo 权限，然后执行：
```sh
hyperfine -S --prepare 'sync; echo 3 | sudo tee /proc/sys/vm/drop_caches' 'grep -R TODO *'
```

<a id="parameterized-benchmarks"></a>
### 参数化基准测试

如果要运行一系列只变动单个参数（例如线程数）的基准测试，可以使用 `-P`/`--parameter-scan` 选项：
```sh
hyperfine --prepare 'make clean' --parameter-scan num_threads 1 12 'make -j {num_threads}'
```
它也支持小数。`-D`/`--parameter-step-size` 选项可用于控制步长：
```sh
hyperfine --parameter-scan delay 0.3 0.7 -D 0.2 'sleep {delay}'
```
这会依次运行 `sleep 0.3`、`sleep 0.5` 和 `sleep 0.7`。

对于非数字参数，也可以使用 `-L`/`--parameter-list` 选项提供取值列表：
```
hyperfine -L compiler g++,clang++ '{compiler} -O2 main.cpp'
```

一个常见用例是在多个 Git 分支间比较同一条命令。使用 `--setup` 可在每组基准测试运行前只切换一次分支，这样分支切换就不会计入被测命令：
```sh
hyperfine \
    --parameter-list branch main,performance-improvements \
    --setup 'git switch {branch}' \
    'python main.py'
```

如果需要在基准命令的每一次单独运行中获得一个唯一值，hyperfine 还会在被测命令内部暴露从 0 开始的 `$HYPERFINE_ITERATION` 环境变量：
```sh
hyperfine -S 'my-command > output-${HYPERFINE_ITERATION}.log'
```

<a id="intermediate-shell"></a>
### 中间 Shell

默认情况下，包括预热运行在内的被测命令都会直接执行，不经过中间 Shell（`--shell=none`）。参数会按类 Shell 的引号规则拆分，因此支持带空格的带引号参数；管道、重定向、环境变量展开、`*`、`~` 等 Shell 语法不会被解释。
这样可以避免 Shell 启动开销以及为扣除该开销而引入的噪声，对快速命令（< 5 ms）尤其重要。

如果命令中包含未加引号的独立 Shell 运算符（如 `&&` 或 `>`），需要显式选择：用 `-S` / `--shell=default` 解释 Shell 语法，或用 `-N` / `--shell=none` 将这些运算符作为字面参数传递。

要启用 Shell 语法，请使用 `-S`（`--shell=default` 的别名）。在 Unix 上它会选择 `sh`（通过 `PATH` 解析），在 Windows 上选择 `cmd.exe`：
```sh
hyperfine -S 'sleep 0.1 && echo done'
```

也可以用 `--shell <SHELL>` 指定特定 Shell：
```sh
hyperfine --shell zsh 'for i in {1..10000}; do echo test; done'
```

`--setup`、`--prepare`、`--conclude` 和 `--cleanup` 命令始终通过 Shell 运行。它们使用 `--shell` 指定的 Shell；若未指定 `--shell` 或其值为 `none`，则使用平台默认 Shell（Unix 上为 `sh`，Windows 上为 `cmd.exe`）。

当被测命令使用 Shell 时，hyperfine 会*扣除 Shell 启动时间*：它会多次以空命令启动 Shell 来测量启动耗时，然后从每次计时结果中减去该时间。


<a id="shell-functions"></a>
### Shell 函数

如果你使用 bash，可以导出 Shell 函数，直接用 hyperfine 对其进行基准测试：

```bash
my_function() { sleep 1; }
export -f my_function
hyperfine --shell=bash my_function
```

否则，可将函数内联到被测命令中：

```sh
hyperfine -S 'my_function() { sleep 1; }; my_function'
```

<a id="environment-variables"></a>
### 环境变量

使用 `--env` 可为基准命令及其对应的 setup、prepare、conclude、cleanup 命令设置环境变量。多个赋值以空格分隔，支持类 Shell 的引号规则，但不进行 Shell 展开：

```sh
hyperfine --env 'OMP_NUM_THREADS=8 CFLAGS="-O3 -march=native"' 'my_command'
```

可以为所有命令统一指定一次，也可以为每条基准命令分别指定：

```sh
hyperfine \
  --env 'OMP_NUM_THREADS=8' './benchmark-cpp' \
  --env 'RAYON_NUM_THREADS=8' './benchmark-rust'
```

使用空的 `--env=''` 表示不覆盖任何变量。变量值中可以包含参数占位符。例如，下面的命令会以 1 到 8 的 `OMP_NUM_THREADS` 对 `my_command` 进行基准测试：

```sh
hyperfine -P threads 1 8 --env 'OMP_NUM_THREADS={threads}' 'my_command'
```

<a id="choosing-metrics-and-units"></a>
### 选择指标与单位

默认情况下，hyperfine 显示实际经过时间（wall-clock time）和内存占用（`time_wall_clock,memory_peak_resident`）。使用 `--metrics` 配合逗号分隔的列表可选择其他指标组合，每个指标后面可以带一个可选单位：

```sh
hyperfine \
    --metrics memory_peak_resident:MiB,time_wall_clock:ms,instructions \
    './baseline' './candidate'
```

可用的指标如下：

- **`time_wall_clock`**：从开始到结束的时间，包含等待时间，单位为秒。

- **`time_user`**：在用户态执行应用和库代码所消耗的 CPU 时间，按线程累加，单位为秒。

  - Linux/macOS：当父进程等待子进程结束时，包含子进程时间。
  - Windows：包含命令及其子进程。

- **`time_system`**：代表程序执行内核代码（例如读取文件）所消耗的 CPU 时间，按线程累加，单位为秒。

  - Linux/macOS：当父进程等待子进程结束时，包含子进程时间。
  - Windows：包含命令及其子进程。

- **`time_cpu`**：总 CPU 时间，每次运行按 `time_user + time_system` 计算，单位为秒。
  它不包含休眠或未执行时的等待时间。CPU 时间按线程累加，因此可能超过实际经过时间：四个线程在四个核心上运行一秒大约会消耗 4 CPU 秒。

- **`memory_peak_resident`**：物理 RAM 中持有的峰值内存，单位为字节。

  - Linux/macOS：峰值常驻集大小（RSS）。这是命令及其子进程（在父进程等待它们时收集其用量）中*单进程*的最大值，*不是整个进程树同时占用的总内存*。在 Linux 上，如果被测命令的峰值 RSS 非常小（低于 hyperfine 启动时继承的峰值，可能是几 MiB），目前将报告这个继承值。
  - Windows：目前不支持。

- **`cpu_cycles`**：消耗的 CPU 周期数。

  - Linux：包含线程和子进程，但不包含内核与虚拟机管理程序的执行。
  - macOS：包含进程线程和内核执行，但不包含子进程。
  - Windows：目前不支持。

- **`instructions`**：完成的 CPU 指令数。

  - Linux/macOS：范围与 `cpu_cycles` 相同。
  - Windows：目前不支持。

- **`cache_references`**：由 CPU 通用缓存事件计数的缓存访问次数。

  - Linux：范围与 `cpu_cycles` 相同。缓存事件的定义取决于 CPU。
  - macOS/Windows：目前不支持。

- **`cache_misses`**：缓存未命中次数。

  - Linux：范围与 `cpu_cycles` 相同。缓存事件的定义取决于 CPU。
  - macOS/Windows：目前不支持。

- **`branch_misses`**：分支预测失败次数。

  - Linux：范围与 `cpu_cycles` 相同。
  - macOS/Windows：目前不支持。

请注意，启用 Shell 时（`--shell=..`）无法使用硬件计数器。

时间测量支持单位 `ns`、`us`、`ms`、`s`、`min` 和 `h`。内存测量支持 `B`、`kB`、`MB`、`GB`、`TB`、`KiB`、`MiB`、`GiB` 和 `TiB`。硬件计数器支持 `count`（1）、`k`（千）、`M`（百万）和 `B`（十亿）。

也可以使用预设来选择一组指标：

| 预设 | 指标 |
|:---|:---|
| `--metrics=default` | `time_wall_clock,memory_peak_resident` |
| `--metrics=time` | `time_wall_clock,time_cpu,time_user,time_system` |
| `--metrics=all` | 所有可用指标 |

<a id="exporting-results"></a>
### 导出结果

Hyperfine 可将结果导出为 CSV、JSON、Markdown、AsciiDoc 和 org-mode。CSV 会导出所有选中的指标，而 Markdown、AsciiDoc 和 org-mode 只包含主指标，即 `--metrics` 中选择的第一个指标。

<a id="markdown"></a>
#### Markdown

可以使用 `--export-markdown <file>` 选项生成如下表格：

| Command | Mean Wall Time [s] | Change | Factor |
|:---|---:|---:|:---|
| `find . -iregex '.*[0-9]\.jpg$'` | 2.275 ± 0.046 |  |  |
| `find . -iname '*[0-9].jpg'` | 1.427 ± 0.026 | -37.3% | (1.6x faster) |
| `fd -HI '.*[0-9]\.jpg$'` | 0.232 ± 0.002 | -89.8% | (9.8x faster) |

<a id="json"></a>
#### JSON

JSON 导出会为每次实测运行（不含预热运行）包含 [选择指标与单位](#choosing-metrics-and-units) 中列出的所有可用指标。

如果想更详细地分析基准测试结果，JSON 输出非常有用。[`scripts/`](https://github.com/sharkdp/hyperfine/tree/master/scripts) 目录中包含许多实用的 Python 程序，可进一步分析基准结果并生成可视化图表，例如运行时长直方图或用于比较多个基准测试的箱须图。

例如，下面两条命令会生成以下图表：

```bash
uvx --from 'git+https://github.com/sharkdp/hyperfine' \
  plot_histogram results.json
uvx --from 'git+https://github.com/sharkdp/hyperfine' \
  plot_whisker results.json
```

| ![](doc/histogram.png) | ![](doc/whisker.png) |
|---:|---:|


<a id="csv"></a>
#### CSV

使用 `--export-csv <file>` 可为每条命令导出一行。`--metrics` 选中的每个指标会按选择顺序生成一组列：`<metric>_unit`、`<metric>_mean`、`<metric>_stddev`、`<metric>_median`、`<metric>_min` 和 `<metric>_max`。

CSV 使用显式指定的单位；若未指定，则使用基本单位（秒、字节或计数）。

<a id="detailed-benchmark-flowchart"></a>
### 基准测试详细流程图

下图说明了使用 `--warmup`、`--prepare <cmd>`、`--setup <cmd>` 或 `--cleanup <cmd>` 等选项时，各类基准测试运行的执行顺序：

![](doc/execution-order.png)

<a id="installation"></a>
## 安装

[![Packaging status](https://repology.org/badge/vertical-allrepos/hyperfine.svg?columns=3&exclude_unsupported=1)](https://repology.org/project/hyperfine/versions)

<a id="on-ubuntu"></a>
### 在 Ubuntu 上

在 Ubuntu 上，hyperfine 可以[从官方仓库安装](https://launchpad.net/ubuntu/+source/rust-hyperfine)：
```
apt install hyperfine
```

或者，若要获取最新版本，可从[发布页面](https://github.com/sharkdp/hyperfine/releases)下载对应的 `.deb` 包，并通过 `dpkg` 安装：
```
wget https://github.com/sharkdp/hyperfine/releases/download/v2.0.0/hyperfine_2.0.0_amd64.deb
sudo dpkg -i hyperfine_2.0.0_amd64.deb
```

<a id="on-fedora"></a>
### 在 Fedora 上

在 Fedora 上，hyperfine 可从官方仓库安装：

```sh
dnf install hyperfine
```

<a id="on-alpine-linux"></a>
### 在 Alpine Linux 上

在 Alpine Linux 上，hyperfine 可以[从官方仓库安装](https://pkgs.alpinelinux.org/packages?name=hyperfine)：
```
apk add hyperfine
```

<a id="on-arch-linux"></a>
### 在 Arch Linux 上

在 Arch Linux 上，hyperfine 可以[从官方仓库安装](https://archlinux.org/packages/extra/x86_64/hyperfine/)：
```
pacman -S hyperfine
```

<a id="on-debian-linux"></a>
### 在 Debian Linux 上

在 Debian Linux 上，hyperfine 可以[从官方仓库安装](https://packages.debian.org/hyperfine)：
```
apt install hyperfine
```

<a id="on-exherbo-linux"></a>
### 在 Exherbo Linux 上

在 Exherbo Linux 上，hyperfine 可以[从 rust 仓库安装](https://gitlab.exherbo.org/exherbo/rust/-/tree/master/packages/sys-apps/hyperfine)：
```
cave resolve -x repository/rust
cave resolve -x hyperfine
```

<a id="on-nixos"></a>
### 在 NixOS 上

在 NixOS 上，hyperfine 可以[从官方仓库安装](https://nixos.org/nixos/packages.html?query=hyperfine)：
```
nix-env -i hyperfine
```

<a id="on-flox"></a>
### 在 Flox 上

在 Flox 上，可按如下方式安装 hyperfine：
```
flox install hyperfine
```
Flox 中 hyperfine 的版本与 Nix 保持一致。

<a id="on-opensuse"></a>
### 在 openSUSE 上

在 openSUSE 上，hyperfine 可以[从官方仓库安装](https://software.opensuse.org/package/hyperfine)：
```
zypper install hyperfine
```

<a id="on-void-linux"></a>
### 在 Void Linux 上

Hyperfine 可通过 xbps 安装：

```
xbps-install -S hyperfine
```

<a id="on-macos"></a>
### 在 macOS 上

Hyperfine 可通过 [Homebrew](https://brew.sh) 安装：
```
brew install hyperfine
```

也可以使用 [MacPorts](https://www.macports.org) 安装：
```
sudo port selfupdate
sudo port install hyperfine
```

<a id="on-freebsd"></a>
### 在 FreeBSD 上

Hyperfine 可通过 pkg 安装：
```
pkg install hyperfine
```

<a id="on-openbsd"></a>
### 在 OpenBSD 上

```
doas pkg_add hyperfine
```

<a id="on-windows"></a>
### 在 Windows 上

Hyperfine 可通过 [Chocolatey](https://community.chocolatey.org/packages/hyperfine)、[Scoop](https://scoop.sh/#/apps?q=hyperfine&s=0&d=1&o=true&id=8f7c10f75ecf5f9e42a862c615257328e2f70f61) 或 [Winget](https://github.com/microsoft/winget-pkgs/tree/master/manifests/s/sharkdp/hyperfine) 安装：
```
choco install hyperfine
```
```
scoop install hyperfine
```
```
winget install hyperfine
```

<a id="with-conda"></a>
### 通过 conda 安装

Hyperfine 可通过 [`conda`](https://conda.io/en/latest/) 从 [`conda-forge`](https://anaconda.org/conda-forge/hyperfine) 频道安装：
```
conda install -c conda-forge hyperfine
```

<a id="with-cargo-linux-macos-windows"></a>
### 通过 cargo 安装（Linux、macOS、Windows）

Hyperfine 可通过 [cargo](https://doc.rust-lang.org/cargo/) 从源码安装：
```
cargo install --locked hyperfine
```

请确保使用 Rust 1.97 或更高版本。

<a id="from-binaries-linux-macos-windows"></a>
### 从二进制文件安装（Linux、macOS、Windows）

从[发布页面](https://github.com/sharkdp/hyperfine/releases)下载对应的归档文件。

<a id="alternative-tools"></a>
## 替代工具

Hyperfine 的灵感来自 [bench](https://github.com/Gabriella439/bench)。

<a id="integration-with-other-tools"></a>
## 与其他工具的集成

[Chronologer](https://github.com/dandavison/chronologer) 是一个使用 `hyperfine` 将基准耗时随 Git 历史变化可视化的工具。

[Bencher](https://github.com/bencherdev/bencher) 是一个持续基准测试工具，支持 `hyperfine`，可用于跟踪基准并在 CI 中发现性能回退。

将 hyperfine 的 JSON 输出拖到 [Venz](https://try.venz.dev) 图表中即可可视化结果，并管理 hyperfine 配置。

请务必查看本仓库中的 [`scripts` 目录](https://github.com/sharkdp/hyperfine/tree/master/scripts)，其中提供了一组处理 `hyperfine` 基准测试结果的工具。

<a id="origin-of-the-name"></a>
## 名称由来

*hyperfine*（超精细）这一名称取自铯 133 的超精细能级，它在[时间基本单位「秒」的定义](https://en.wikipedia.org/wiki/Second#History_of_definition)中起着关键作用。

<a id="citing-hyperfine"></a>
## 引用 hyperfine

感谢你在研究工作中考虑引用 hyperfine。有关如何正确引用 hyperfine 的信息，请参阅侧边栏中的说明。

<a id="license"></a>
## 许可证

`hyperfine` 采用 MIT 许可证和 Apache License 2.0 双重授权。

详情请参阅 [LICENSE-APACHE](LICENSE-APACHE) 和 [LICENSE-MIT](LICENSE-MIT) 文件。

# 第三方组件与设计参考

- [Freefall](https://github.com/walidboulanouar/freefall) 提供了桌面语音操作的设计参考。[sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) 的在线 Zipformer CTC 实现提供了模型输入、缓存和解码协议参考。声羽的托盘、GUI、指令、插件、模型适配和解码流程在此工作区以 Rust 和 Slint 独立实现。
- [Zipformer Small CTC 中文 INT8](https://huggingface.co/csukuangfj/sherpa-onnx-streaming-zipformer-small-ctc-zh-int8-2025-04-01) 使用上游模型及配套词表，修订号 `763e4e5169ede1a08c65ee03b20ee6adb797ad0a`。模型仓库标注 Apache-2.0，见 [许可证](licenses/Zipformer-Apache-2.0.txt)。源码包不含模型，便携包附原始模型和词表。
- [English streaming Zipformer2 INT8](https://huggingface.co/csukuangfj/sherpa-onnx-streaming-zipformer-en-2023-06-26/tree/672fbf1b30579d6585301139bb363f42a0ad4a24) supplies the English encoder, prediction network, joiner and 500-piece vocabulary. The portable release includes the original chunk-16-left-128 files and tokens.txt from revision `672fbf1b30579d6585301139bb363f42a0ad4a24` under [Apache-2.0](licenses/Zipformer-Apache-2.0.txt). See `scripts/components.py` for SHA-256 checksums.
- [ONNX Runtime 1.23.2](https://pypi.org/project/onnxruntime/1.23.2/) 提供 CPU 推理。原生动态库随便携包分发，相关文件为 `onnxruntime-LICENSE` 和 `onnxruntime-ThirdPartyNotices.txt`。下载地址、构建版本和 SHA-256 固定在 `scripts/components.py`。
- [Slint](https://slint.dev/) 提供用户界面和软件渲染，工作台顶部可进入「关于」。相关条款见 [Slint 许可](licenses/LicenseRef-Slint-Royalty-free-2.0.md)。
- [Rust 依赖清单及许可文本](licenses/Rust-notices.txt) 收录构建时 Cargo 元数据中的平台及构建依赖和可获得的包内许可文件。确切版本见源码包内的 `Cargo.lock`。
- 拼音匹配使用 [pinyin 0.11.0](https://crates.io/crates/pinyin/0.11.0)，见[许可文本](licenses/pinyin.txt)。

- [Laya Multilingual](https://huggingface.co/convaiinnovations/laya-multilingual) 来自 ConvAI Innovations，Linux 包内含 [soyelmismo 的 INT8 ONNX 与分词器](https://huggingface.co/soyelmismo/laya-multilingual-onnx/tree/0966c4fa58da6878b39e7e14cb5e93313b82d828)，权重及分词器原样打包，均按模型卡标注使用 [Apache-2.0](licenses/Zipformer-Apache-2.0.txt)。下载校验见 `scripts/decision.py`。相关论文为 [From Laya to Vega](https://doi.org/10.20944/preprints202611.0781.v1)。
- 本地 Rust 决策器参考 [Laya](https://github.com/NandhaKishorM/laya) 和 [EdgeJev](https://github.com/yzfly/edgejev) 的输入布局。Laya 为独立开源实现，和 TypeSafe 托管模型有不同的权重和评分方式。
- [新增依赖的许可文本](licenses/Rust-0.3-additions.txt) 补充本次已获取的 Rust 依赖。

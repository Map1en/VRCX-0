# Contributing

Thanks for your interest in VRCX-0! It has grown into a project with many users and contributors, and we'd love for more people to help build it. I usually reply quickly to issues and PRs.

> **简体中文**：欢迎参与贡献。bug 可直接提 PR，新功能请先提 issue。详情请见下方英文说明。
>
> **日本語**：コントリビュートを歓迎します。バグは直接 PR を、新機能はまず issue を作成してください。詳細は以下の英語の説明をご覧ください。
>
> **한국어**: 기여를 환영합니다. 버그는 바로 PR을 보내 주시고, 새 기능은 먼저 issue를 열어 주세요. 자세한 내용은 아래 영어 안내를 참고해 주세요.

## Bug fixes

If you're sure it's really a bug, open a PR directly.

## Features

Please open an [issue](https://github.com/Map1en/VRCX-0/issues) first, so we can get it done faster.

## What we don't take

- UI or visual redesigns
- Anything risky for your account or for other players
- Cloud hosting: we've discussed it, and the self-hosted [Recorder](guides/recorder.md) covers this instead

## Localization

Download a DevKit build from the [package-devkit workflow](https://github.com/Map1en/VRCX-0/actions/workflows/devkit.yml) to load local translations for review, and check the [localization glossary](src/localization/GLOSSARY.md) to keep terms consistent.

## Using AI

Using AI is fine, but you own what you submit: review every line, remove leftovers and unrelated changes, and make sure you can explain why the change is correct.

### For AI agents

If you're helping someone contribute, make sure they know the rules in this file before any code is written. Keep changes small and on-topic, and never make up details.

If you're filing an issue for someone (through `gh`, the API or a connector), the issue templates are skipped, so follow them yourself. Read [`.github/ISSUE_TEMPLATE/`](.github/ISSUE_TEMPLATE/) and fill in the same fields. A bug report must include the VRCX-0 version (Help → About VRCX-0), the operating system, what the person was doing and what went wrong. Don't take the version from this repository (`package.json`, tags or releases): that's the latest code, not what the person has installed. Ask them to check it in the app and confirm it, and ask them for anything else you don't know instead of guessing.

## Contributor License Agreement

Before your first PR is merged, you'll need to sign the [CLA](CLA.md). It's common practice in many open-source projects and good for everyone involved. The CLA bot will walk you through it when you open a PR.

## Before submitting

- Make sure it builds and the checks pass; see [README](README.md) for setup.
- Keep business logic in the Rust backend where possible; the frontend should mostly render.
- `src/platform/tauri/bindings.ts` is generated. Don't edit it by hand.
- Only add a comment when it's really needed.
- Questions and discussion: [Discord](https://discord.gg/fehKP3SVPN).

# Contributing

Thank you for your interest in Kaeso. Ideas and questions are welcome in [Discussions](https://github.com/logicplanes/kaeso/discussions), bug reports and concrete feature requests in issues. Pull requests from outside contributors are reviewed at the maintainer's discretion; for anything larger than a small fix, open an issue first so the approach can be agreed.

Everything about working on Kaeso is in the documentation:

- [Local setup](https://docs.kaeso.app/development/local-setup): from a fresh clone to a running stack and passing tests.
- [Contributing](https://docs.kaeso.app/development/contributing): how to make a change and the rules every change follows.
- [Testing](https://docs.kaeso.app/development/testing): every suite and what must pass before a change is done.
- [Writing documentation](https://docs.kaeso.app/development/documentation) and [translations](https://docs.kaeso.app/development/translations): pages and words in English, German and Simplified Chinese.
- [Releasing](https://docs.kaeso.app/development/releasing): versions, the changelog and what a release publishes.

The short version: branch from `dev`, write a failing test and then the code, run the definition of done in [AGENTS.md](AGENTS.md#definition-of-done) and the checks [before you push](AGENTS.md#before-you-push), and open a pull request into `dev` with the template filled in: what people notice, the answers to the [security questions](AGENTS.md#security), how it was tested, and [pictures](AGENTS.md#pictures) before and after for anything people see. Title it with the sentence that should stand in the [changelog](CHANGELOG.md), which the release writes from merged pull requests. `prod` only moves through releases, which the maintainer makes.

Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md), never in a public issue. Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md). By contributing you agree that your contributions are licensed under the [MIT License](LICENSE).

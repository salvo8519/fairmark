# Builds the manylinux wheel for Linux arm64 (runner ubuntu-24.04-arm, linux/arm64).
# Not built: the Release workflow reads this FROM line (.github/release/pinned-image.sh), and
# Dependabot updates the digest (.github/dependabot.yml, docs/en/project/dependencies.md).
# Kept outside .github/: GitHub refuses a Dependabot pull request of the docker ecosystem that
# changes a file under .github/ (#471).
FROM quay.io/pypa/manylinux2014_aarch64:latest@sha256:9ca301a3e225feaec0fb59af402586a512dbf89d1c0db74984a7c9b60d20d1a0

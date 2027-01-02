# Builds the manylinux wheel for Linux arm64 (runner ubuntu-24.04-arm, linux/arm64).
# Not built: the Release workflow reads this FROM line (.github/release/pinned-image.sh), and
# Dependabot updates the digest (.github/dependabot.yml, docs/en/project/dependencies.md).
# Kept outside .github/: GitHub refuses a Dependabot pull request of the docker ecosystem that
# changes a file under .github/ (#471).
FROM quay.io/pypa/manylinux2014_aarch64:latest@sha256:cf206ce19f57ee3d17c974818eb5a95e230374f8d67ecce1b06085cd237c4576

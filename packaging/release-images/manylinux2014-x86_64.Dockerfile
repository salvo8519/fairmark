# Builds the manylinux wheel for Linux x86_64 (runner ubuntu-latest, linux/amd64).
# Not built: the Release workflow reads this FROM line (.github/release/pinned-image.sh), and
# Dependabot updates the digest (.github/dependabot.yml, docs/en/project/dependencies.md).
# Kept outside .github/: GitHub refuses a Dependabot pull request of the docker ecosystem that
# changes a file under .github/ (#471).
FROM quay.io/pypa/manylinux2014_x86_64:latest@sha256:87d00d62fe5a878c2ac82a1b6dd025b930ff665db6204298eff11f5d13cd0c35

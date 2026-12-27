# Builds the manylinux wheel for Linux x86_64 (runner ubuntu-latest, linux/amd64).
# Not built: the Release workflow reads this FROM line (.github/release/pinned-image.sh), and
# Dependabot updates the digest (.github/dependabot.yml, docs/en/project/dependencies.md).
# Kept outside .github/: GitHub refuses a Dependabot pull request of the docker ecosystem that
# changes a file under .github/ (#471).
FROM quay.io/pypa/manylinux2014_x86_64:latest@sha256:f81113e126974508e12937930bb5a5bcee46584068c63bad39b0c2f55b9ed302

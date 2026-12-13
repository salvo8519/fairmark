"""Entry point of the Fairmark extension for Claude Desktop (bundled as ``src/server.py``).

Claude Desktop runs it with ``uv run``, which installs the ``fairmark[mcp]`` version pinned in
the bundle's ``pyproject.toml``. It starts the same stdio server as ``fairmark-mcp``, with the
options of the manifest's ``mcp_config``; it adds no logic of its own.
"""

from fairmark.mcp_server import main

if __name__ == "__main__":
    main()

"""Drives `decker mcp` with the official Python SDK, as an assistant does.

    python3 mcp_client.py <the decker program> <a folder with `paper` and `talk`, which it may change>

Ends with an error when the SDK, or the JSON Schema of a tool, refuses something.
"""

import asyncio
import pathlib
import sys

import jsonschema
from mcp import StdioServerParameters
from mcp.client.client import Client
from mcp.client.stdio import stdio_client


async def talk(decker: str, folder: pathlib.Path) -> None:
    """Lists the tools, checks their schemas, and calls some of them."""
    server = StdioServerParameters(command=decker, args=["mcp", "--root", str(folder), "--allow", "export"])
    paper, slides = str(folder / "paper"), str(folder / "talk")
    calls = [
        ("list_documents", {}),
        ("describe_fields", {"of": "element"}),
        ("outline", {"document": paper}),
        ("read", {"document": slides}),
        ("render", {"document": paper, "page": 1}),
        ("edit_document", {"document": paper, "label": "Add", "edits": [{"op": "insert", "markdown": "With $x^2$."}]}),
        ("export", {"document": paper, "format": "word", "to": str(folder / "paper.docx")}),
        ("export", {"document": paper, "format": "pdf", "to": str(folder / "paper.pdf"), "pdf": {"anonymous": True}}),
        ("save", {"document": paper}),
    ]
    async with Client(stdio_client(server)) as client:
        tools = (await client.list_tools()).tools
        for tool in tools:
            jsonschema.Draft202012Validator.check_schema(tool.input_schema)
            if tool.output_schema:
                jsonschema.Draft202012Validator.check_schema(tool.output_schema)
        print(f"{len(tools)} tools, with valid schemas")
        for name, arguments in calls:
            result = await client.call_tool(name, arguments)
            assert not result.is_error, f"{name}: {result.content}"
            print(f"{name}: accepted")
        # A call given up leaves the server to the next one.
        slow = asyncio.create_task(client.call_tool("render", {"document": paper, "page": 1}))
        await asyncio.sleep(0.05)
        slow.cancel()
        await asyncio.wait_for(client.call_tool("list_documents", {}), timeout=60)
        print("after a call given up: accepted")
        # What is wrong must be an answer, not the end of the program.
        refused = await client.call_tool("outline", {"document": str(folder / "nothing")})
        assert refused.is_error, "a document that is not there was opened"
    assert "With $x^2$." in (folder / "paper" / "document.md").read_text(encoding="utf-8")


if __name__ == "__main__":
    asyncio.run(talk(sys.argv[1], pathlib.Path(sys.argv[2]).resolve()))

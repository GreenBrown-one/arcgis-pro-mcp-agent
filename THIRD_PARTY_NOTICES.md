# Third-party notices

## ArcGIS Outputs for Windows

The new outputs/ application and its distribution are covered by the
[noncommercial license](LICENSE) for original contributions. ArcGIS Pro,
ArcPy, the Python and Tcl/Tk runtimes, and the Windows .NET Framework are
external prerequisites. None are bundled. The synthetic example uses
fictional geometry. The notices below concern other components in the
source repository, which are not included in the Outputs application.

## Earlier assistant preview

The previous AI assistant preview packages source-derived components from
[nicogis/MCP-Server-ArcGIS-Pro-AddIn](https://github.com/nicogis/MCP-Server-ArcGIS-Pro-AddIn),
revision `e3383804d1682ed56b8e9dffda3e639064fb5230`. Its MIT license is copied
verbatim in `licenses/nicogis-mcp-arcgis-pro-addin/LICENSE` (Git blob
`f853e36a29acb2a37c05abee5886d39645f44433`).

Codex CLI is an external prerequisite and is not redistributed by the assistant.
No Esri ArcGIS runtime assembly is redistributed.

## Project Library for Windows

The new library/ application and its corresponding distribution are subject
to the [noncommercial license](LICENSE) for original additions. No previously
granted license is withdrawn. The original assistant code (including its bridge,
MCP and AI desktop components) from [v0.2.0-preview.1](https://github.com/GreenBrown-one/arcgis-pro-mcp-agent/tree/v0.2.0-preview.1)
remains MIT licensed. Its [MIT notice](licenses/legacy-0.2.0-preview.1/LICENSE)
is preserved, including for previously licensed material reused in the library.

The project library includes unmodified Rust, Tauri and React dependencies.
Package versions, license texts and source links (including the original sources
of MPL-2.0 crates) are in [distribution notices](licenses/distribution-notices.txt)
and [Rust copyright notices](licenses/Rust-library-copyright.html.txt).
Third-party licenses apply independently. No ArcGIS, ArcPy, WebView2, model
or cloud service is bundled. Product names belong to their respective owners.
This independent project is not endorsed by Esri or OpenAI.

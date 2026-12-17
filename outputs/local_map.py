"""Create a data-free local map without loading the default online basemap."""
import json
from pathlib import Path


def create_local_map(project, name):
    template = Path(__file__).with_name("empty-local.mapx")
    if not template.is_file() or template.stat().st_size > 65536:
        raise ValueError("local_map_template_unavailable")
    document = json.loads(template.read_text(encoding="utf-8"))
    definition = document.get("mapDefinition", {})
    if (document.get("type") != "CIMMapDocument" or definition.get("mapType") != "Map"
            or definition.get("layers") or document.get("layerDefinitions")):
        raise ValueError("local_map_template_invalid")

    def data_free(value):
        if isinstance(value, dict):
            return all(key not in {"dataConnection", "dataSource", "workspaceConnectionString", "url", "serviceURL"}
                       and data_free(item) for key, item in value.items())
        if isinstance(value, list):
            return all(data_free(item) for item in value)
        return not isinstance(value, str) or not ("://" in value or value.startswith("\\\\"))

    if not data_free(document):
        raise ValueError("local_map_template_contains_source")
    previous = {item.URI for item in project.listMaps()}
    # Disable ArcGIS import logs, keeping the output limited to project artifacts.
    project.importDocument(str(template), include_layout=False, reuse_existing_maps=False, log_files=False)
    added = [item for item in project.listMaps() if item.URI not in previous]
    if len(added) != 1 or added[0].listLayers():
        raise ValueError("local_map_template_import_failed")
    added[0].name = name
    return added[0]

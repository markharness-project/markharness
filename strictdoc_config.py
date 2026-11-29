from strictdoc.api import ProjectConfig


def create_config() -> ProjectConfig:
    return ProjectConfig(
        project_title="markharness Documentation",
        include_doc_paths=["/docs/strictdoc/", "/spec/"],
    )

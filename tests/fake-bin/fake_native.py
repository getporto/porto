"""Deterministic mock native tools for recipe apply smoke tests.

These scripts never contact registries. They update the native manifest in a
disposable checkout just enough for Porto to re-plan and verify the recipe.
"""

from __future__ import annotations

import json
import pathlib
import re
import sys


def pnpm() -> int:
    args = sys.argv[1:]
    root = pathlib.Path.cwd()
    if not args:
        return 0
    if args[0] in {"add", "install"}:
        dev = "--save-dev" in args or "-D" in args
        specs = [arg for arg in args[1:] if not arg.startswith("-")]
        path = root / "package.json"
        data = json.loads(path.read_text())
        section = "devDependencies" if dev else "dependencies"
        data.setdefault(section, {})
        for spec in specs:
            name, constraint = split_js_spec(spec)
            data[section][name] = constraint or "*"
        path.write_text(json.dumps(data, indent=2) + "\n")
        return 0
    if args[0] == "exec":
        command = args[1:]
        if len(command) >= 2 and command[0] == "prisma" and command[1] == "generate":
            return prisma_generate(root)
        if command and command[0] == "dashild" and len(command) >= 2 and command[1] == "init":
            return dashild_init(root, command[2:])
        sys.stderr.write(f"fake pnpm: unexpected exec command: {' '.join(command)}\n")
        return 1
    sys.stderr.write(f"fake pnpm: unexpected arguments: {' '.join(args)}\n")
    return 1


def split_js_spec(spec: str) -> tuple[str, str | None]:
    if spec.startswith("@"):
        index = spec.find("@", 1)
    else:
        index = spec.find("@")
    if index == -1:
        return spec, None
    return spec[:index], spec[index + 1 :]


def prisma_generate(root: pathlib.Path) -> int:
    schema = (root / "prisma" / "schema.prisma").read_text()
    models = re.findall(r"(?m)^\s*model\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{", schema)
    output = root / "src" / "generated" / "dashild" / "dashild-metadata.json"
    output.parent.mkdir(parents=True, exist_ok=True)
    metadata = {
        "formatVersion": 1,
        "schemaPath": str((root / "prisma" / "schema.prisma").resolve()),
        "models": [{"name": model, "fields": []} for model in models],
        "enums": [],
    }
    output.write_text(json.dumps(metadata, indent=2) + "\n")
    client = root / "src" / "generated" / "prisma" / "client.ts"
    client.parent.mkdir(parents=True, exist_ok=True)
    client.write_text("export class PrismaClient {}\n")
    return 0


def dashild_init(root: pathlib.Path, args: list[str]) -> int:
    auth = "none"
    index = 0
    while index < len(args):
        if args[index] == "--auth" and index + 1 < len(args):
            auth = args[index + 1]
            index += 2
        else:
            index += 1
    app_dir = "src/app" if (root / "src" / "app").is_dir() else "app"
    lib_dir = (
        "src/lib"
        if (root / "src" / "lib").is_dir()
        else "lib"
        if (root / "lib").is_dir()
        else "src/lib"
        if app_dir.startswith("src/")
        else "lib"
    )
    components_dir = (
        "src/components"
        if (root / "src" / "components").is_dir()
        else "components"
        if (root / "components").is_dir()
        else "src/components"
        if app_dir.startswith("src/")
        else "components"
    )
    route = f"{app_dir}/admin/[[...dashild]]/page.tsx"
    files = [
        "src/dashild/panel.ts",
        "src/dashild/policies.ts",
        "src/dashild/actions/index.ts",
        "src/dashild/icons.tsx",
        "src/dashild/runtime.ts",
        "src/dashild/server.ts",
        f"{lib_dir}/safe-redirect.ts",
        "src/dashild/registry.tsx",
        route,
    ]
    if auth == "better-auth":
        files.extend(
            [
                f"{lib_dir}/auth.ts",
                f"{lib_dir}/auth-client.ts",
                f"{lib_dir}/auth-actions.ts",
                f"{lib_dir}/email.ts",
                f"{lib_dir}/session.ts",
                f"{app_dir}/api/auth/[...all]/route.ts",
                f"{app_dir}/login/page.tsx",
                f"{app_dir}/signup/page.tsx",
                f"{app_dir}/forgot-password/page.tsx",
                f"{app_dir}/reset-password/page.tsx",
                f"{components_dir}/dashild/login-form.tsx",
                f"{components_dir}/dashild/signup-form.tsx",
                f"{components_dir}/dashild/forgot-password-form.tsx",
                f"{components_dir}/dashild/reset-password-form.tsx",
            ]
        )
    for relative in files:
        path = root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("// dashild:generated 0.1.0-alpha.15\nexport default {};\n")
    if auth == "better-auth":
        schema_path = root / "prisma" / "schema.prisma"
        schema = schema_path.read_text()
        if "model User {" not in schema:
            schema += (
                "\nmodel User {\n  id String @id\n}\n\n"
                "model Session {\n  id String @id\n}\n\n"
                "model Account {\n  id String @id\n}\n\n"
                "model Verification {\n  id String @id\n}\n"
            )
            schema_path.write_text(schema)
        env_example = root / ".env.example"
        env_text = env_example.read_text() if env_example.exists() else ""
        if "BETTER_AUTH_SECRET=" not in env_text:
            env_text += '\nBETTER_AUTH_SECRET=""\n'
            env_example.write_text(env_text)
    package_path = root / "package.json"
    package = json.loads(package_path.read_text())
    package.setdefault("scripts", {})["dashild"] = "dashild"
    package_path.write_text(json.dumps(package, indent=2) + "\n")
    return 0


def cargo() -> int:
    args = sys.argv[1:]
    root = pathlib.Path.cwd()
    if not args or args[0] != "add":
        sys.stderr.write(f"fake cargo: unexpected arguments: {' '.join(args)}\n")
        return 1
    dev = "--dev" in args
    operands = [arg for arg in args[1:] if not arg.startswith("-")]
    path = root / "Cargo.toml"
    text = path.read_text()
    section = "dev-dependencies" if dev else "dependencies"
    entries = []
    for operand in operands:
        name, _, constraint = operand.partition("@")
        entries.append(f'{name} = "{constraint or "*"}"')
    text = add_toml_entries(text, section, entries)
    path.write_text(text)
    return 0


def add_toml_entries(text: str, section: str, entries: list[str]) -> str:
    lines = text.splitlines()
    header = f"[{section}]"
    try:
        start = lines.index(header)
    except ValueError:
        result = text.rstrip() + "\n\n" + header + "\n" + "\n".join(entries) + "\n"
        return result
    end = len(lines)
    for index in range(start + 1, len(lines)):
        if lines[index].startswith("["):
            end = index
            break
    lines[end:end] = entries
    return "\n".join(lines) + "\n"


def go() -> int:
    args = sys.argv[1:]
    root = pathlib.Path.cwd()
    if not args or args[0] != "get":
        sys.stderr.write(f"fake go: unexpected arguments: {' '.join(args)}\n")
        return 1
    path = root / "go.mod"
    text = path.read_text().rstrip() + "\n"
    for operand in args[1:]:
        module, _, version = operand.partition("@")
        line = f"require {module} {version}"
        if line not in text:
            text += line + "\n"
    path.write_text(text)
    return 0


def composer() -> int:
    args = sys.argv[1:]
    root = pathlib.Path.cwd()
    if not args or args[0] != "require":
        sys.stderr.write(f"fake composer: unexpected arguments: {' '.join(args)}\n")
        return 1
    dev = "--dev" in args
    specs = [arg for arg in args[1:] if not arg.startswith("-")]
    manifest_path = root / "composer.json"
    manifest = json.loads(manifest_path.read_text())
    section = "require-dev" if dev else "require"
    manifest.setdefault(section, {})
    lock_path = root / "composer.lock"
    lock = json.loads(lock_path.read_text()) if lock_path.exists() else {"packages": []}
    packages = lock.setdefault("packages", [])
    for spec in specs:
        name, _, constraint = spec.partition(":")
        manifest[section][name] = constraint
        version = "v" + normalize_version(constraint)
        entry = next((item for item in packages if item.get("name") == name), None)
        if entry is None:
            packages.append({"name": name, "version": version})
        else:
            entry["version"] = version
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")
    lock_path.write_text(json.dumps(lock, indent=2) + "\n")
    return 0


def normalize_version(constraint: str) -> str:
    value = constraint.lstrip("^~=v")
    parts = value.split(".")
    while len(parts) < 3:
        parts.append("0")
    return ".".join(parts[:3])
